//! Keeps looking for Bluetooth controllers in pairing mode and pairs them with this PC.
//!
//! Switch 2 controllers have their own protocol (see `ble`); they share the switch and the
//! status kept here. Everything else is paired through the system: WinRT on Windows, BlueZ on
//! Linux. A controller that is already paired connects by itself when it is switched on.

use super::engine::PairState;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long "paired" and "could not pair" stay on screen.
const NEWS_FOR: Duration = Duration::from_secs(12);

#[derive(Default)]
struct Status {
    pairing: Option<String>,
    paired: Option<(String, Instant)>,
    failed: Option<(String, Instant)>,
}

/// Shared by everything that talks to the Bluetooth radio.
#[derive(Default)]
pub(super) struct PairLink {
    enabled: AtomicBool,
    /// A game runs with a controller connected: searching would only add lag to it.
    paused: AtomicBool,
    /// A Switch 2 controller is being connected; BlueZ cannot do that while it searches.
    #[cfg(target_os = "linux")]
    pub(super) radio_busy: AtomicBool,
    stop: AtomicBool,
    status: Mutex<Status>,
}

impl PairLink {
    pub(super) fn enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    fn searching(&self) -> bool {
        self.enabled() && !self.paused.load(Ordering::SeqCst)
    }

    pub(super) fn begin(&self, name: &str) {
        super::ble::log(&format!("Pairing {name}"));
        if let Ok(mut status) = self.status.lock() {
            status.pairing = Some(name.to_owned());
            status.failed = None;
        }
    }

    /// The controller being paired is in. Does nothing when none was.
    pub(super) fn done(&self) {
        if let Ok(mut status) = self.status.lock()
            && let Some(name) = status.pairing.take()
        {
            super::ble::log(&format!("Paired {name}"));
            status.paired = Some((name, Instant::now()));
        }
    }

    pub(super) fn fail(&self, reason: &str) {
        if let Ok(mut status) = self.status.lock()
            && let Some(name) = status.pairing.take()
        {
            super::ble::log(&format!("Pairing {name} failed: {reason}"));
            status.failed = Some((
                format!(
                    "Could not pair {name} ({reason}). Hold its pairing button until the lights flash; it is tried again."
                ),
                Instant::now(),
            ));
        }
    }
}

/// The search for every controller the system can pair.
pub(super) struct AutoPair {
    pub(super) link: Arc<PairLink>,
}

impl AutoPair {
    pub(super) fn start() -> Self {
        let link = Arc::new(PairLink::default());
        let worker = link.clone();
        let _ = std::thread::Builder::new()
            .name("vl-controller-pairing".to_owned())
            .spawn(move || system::run(&worker));
        Self { link }
    }

    pub(super) fn set_enabled(&self, on: bool) {
        self.link.enabled.store(on, Ordering::SeqCst);
    }

    pub(super) fn set_paused(&self, on: bool) {
        self.link.paused.store(on, Ordering::SeqCst);
    }

    /// What to show, with what the Switch 2 side is waiting for when nothing else goes on.
    pub(super) fn state(&self, switch2: PairState) -> PairState {
        if let Ok(status) = self.link.status.lock() {
            if let Some(name) = &status.pairing {
                return PairState::Pairing(name.clone());
            }
            if let Some((name, at)) = &status.paired
                && at.elapsed() < NEWS_FOR
            {
                return PairState::Paired(name.clone());
            }
        }
        if self.link.enabled() {
            PairState::Searching
        } else {
            switch2
        }
    }

    pub(super) fn note(&self) -> Option<String> {
        self.link.status.lock().ok().and_then(|status| {
            status
                .failed
                .as_ref()
                .filter(|(_, at)| at.elapsed() < NEWS_FOR)
                .map(|(text, _)| text.clone())
        })
    }
}

impl Drop for AutoPair {
    fn drop(&mut self) {
        self.link.stop.store(true, Ordering::SeqCst);
    }
}

/// Tells a game controller from the headphones and phones that are also in pairing mode.
/// `class` is the Bluetooth class of device; when a device has one, it decides.
fn is_controller(name: &str, class: Option<u32>) -> bool {
    if let Some(class) = class.filter(|class| *class != 0) {
        // Major class 5 is a peripheral; minor 1 is a joystick and 2 a gamepad.
        return (class >> 8) & 0x1F == 5 && matches!((class >> 2) & 0x0F, 1 | 2);
    }
    let name = name.to_ascii_lowercase();
    if ["headset", "headphone", "adapter", "remote", "earbud"]
        .iter()
        .any(|word| name.contains(word))
    {
        return false;
    }
    [
        "dualsense",
        "dualshock",
        "xbox",
        "controller",
        "gamepad",
        "joy-con",
        "steam ctrl",
        "8bitdo",
        "gamesir",
    ]
    .iter()
    .any(|word| name.contains(word))
}

/// Spaces out attempts on a controller that refuses, so it is not asked without pause.
#[derive(Default)]
pub(super) struct Tries(HashMap<String, (u32, Instant)>);

impl Tries {
    fn wait(count: u32) -> Duration {
        Duration::from_secs(match count {
            0 => 0,
            1 => 8,
            2 => 20,
            3 => 45,
            _ => 90,
        })
    }

    pub(super) fn may(&self, id: &str, now: Instant) -> bool {
        self.0
            .get(id)
            .is_none_or(|(count, at)| now.duration_since(*at) >= Self::wait(*count))
    }

    pub(super) fn failed(&mut self, id: &str, now: Instant) {
        let entry = self.0.entry(id.to_owned()).or_insert((0, now));
        *entry = (entry.0 + 1, now);
    }

    pub(super) fn clear(&mut self, id: &str) {
        self.0.remove(id);
    }
}

/// Sleeps in short steps so closing the launcher does not wait for it.
fn rest(link: &PairLink, time: Duration) {
    let until = Instant::now() + time;
    while Instant::now() < until && !link.stop.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(150));
    }
}

#[cfg(target_os = "windows")]
mod system {
    use super::*;
    use std::sync::mpsc::{Sender, channel};
    use windows::Devices::Bluetooth::{BluetoothDevice, BluetoothLEDevice};
    use windows::Devices::Enumeration::{
        DeviceInformation, DeviceInformationCustomPairing, DeviceInformationUpdate,
        DevicePairingKinds, DevicePairingRequestedEventArgs, DevicePairingResultStatus,
        DeviceWatcher,
    };
    use windows::Foundation::TypedEventHandler;

    /// Windows searches for about this long after a watcher starts.
    const ROUND: Duration = Duration::from_secs(32);

    type Heard = (bool, DeviceInformation);

    pub(super) fn run(link: &PairLink) {
        let mut tries = Tries::default();
        while !link.stop.load(Ordering::SeqCst) {
            if link.searching()
                && let Err(error) = round(link, &mut tries)
            {
                // Bluetooth can be off or missing; it is asked again a little later.
                super::super::ble::log(&format!("Controller search: {}", error.message()));
                rest(link, Duration::from_secs(10));
            }
            rest(link, Duration::from_secs(1));
        }
    }

    /// Reports every unpaired device the moment Windows hears it.
    fn watch(classic: bool, heard: Sender<Heard>) -> windows::core::Result<DeviceWatcher> {
        let selector = if classic {
            BluetoothDevice::GetDeviceSelectorFromPairingState(false)?
        } else {
            BluetoothLEDevice::GetDeviceSelectorFromPairingState(false)?
        };
        let watcher = DeviceInformation::CreateWatcherAqsFilter(&selector)?;
        let heard = Mutex::new(heard);
        watcher.Added(&TypedEventHandler::<DeviceWatcher, DeviceInformation>::new(
            move |_, info| {
                if let Some(info) = info.as_ref()
                    && let Ok(heard) = heard.lock()
                {
                    let _ = heard.send((classic, info.clone()));
                }
                Ok(())
            },
        ))?;
        // Without a listener for these the watcher does not keep reporting.
        watcher.Updated(
            &TypedEventHandler::<DeviceWatcher, DeviceInformationUpdate>::new(|_, _| Ok(())),
        )?;
        watcher.Start()?;
        Ok(watcher)
    }

    /// One search. Classic Bluetooth covers PlayStation, Switch and older Xbox controllers, low
    /// energy the newer Xbox ones.
    fn round(link: &PairLink, tries: &mut Tries) -> windows::core::Result<()> {
        let (heard, devices) = channel();
        let classic = watch(true, heard.clone())?;
        let low_energy = watch(false, heard)?;
        let until = Instant::now() + ROUND;
        while Instant::now() < until && link.searching() && !link.stop.load(Ordering::SeqCst) {
            if let Ok((classic, info)) = devices.recv_timeout(Duration::from_millis(250))
                && consider(link, classic, &info, tries).unwrap_or(false)
            {
                // Start over, so a controller that refused is reported again.
                break;
            }
        }
        let _ = classic.Stop();
        let _ = low_energy.Stop();
        Ok(())
    }

    /// Pairs the device when it is a controller. True when it was one.
    fn consider(
        link: &PairLink,
        classic: bool,
        info: &DeviceInformation,
        tries: &mut Tries,
    ) -> windows::core::Result<bool> {
        let name = info.Name().map(|name| name.to_string()).unwrap_or_default();
        let class = classic.then(|| class_of(info)).flatten();
        // A Switch 2 controller calls out over low energy and drops this kind of pairing.
        let nintendo = !classic && (name.contains("Joy-Con") || name == "Pro Controller");
        if nintendo || !is_controller(&name, class) {
            return Ok(false);
        }
        let id = info.Id()?.to_string();
        if !tries.may(&id, Instant::now()) {
            return Ok(false);
        }
        let name = if name.trim().is_empty() {
            "a controller".to_owned()
        } else {
            name
        };
        link.begin(&name);
        match pair(info) {
            Ok(DevicePairingResultStatus::Paired | DevicePairingResultStatus::AlreadyPaired) => {
                tries.clear(&id);
                link.done();
            }
            Ok(status) => {
                tries.failed(&id, Instant::now());
                link.fail(reason(status));
            }
            Err(error) => {
                tries.failed(&id, Instant::now());
                link.fail(error.message().trim());
            }
        }
        Ok(true)
    }

    fn class_of(info: &DeviceInformation) -> Option<u32> {
        BluetoothDevice::FromIdAsync(&info.Id().ok()?)
            .ok()?
            .join()
            .ok()?
            .ClassOfDevice()
            .ok()?
            .RawValue()
            .ok()
    }

    fn pair(info: &DeviceInformation) -> windows::core::Result<DevicePairingResultStatus> {
        let custom = info.Pairing()?.Custom()?;
        let accept = TypedEventHandler::<
            DeviceInformationCustomPairing,
            DevicePairingRequestedEventArgs,
        >::new(|_, args| match args.as_ref() {
            Some(args) => args.Accept(),
            None => Ok(()),
        });
        let token = custom.PairingRequested(&accept)?;
        // Controllers have no screen, so there is never a code to compare.
        let result = custom
            .PairAsync(DevicePairingKinds::ConfirmOnly)
            .and_then(|operation| operation.join())
            .and_then(|result| result.Status());
        let _ = custom.RemovePairingRequested(token);
        result
    }

    fn reason(status: DevicePairingResultStatus) -> &'static str {
        match status {
            DevicePairingResultStatus::NotReadyToPair | DevicePairingResultStatus::NotPaired => {
                "it left pairing mode"
            }
            DevicePairingResultStatus::ConnectionRejected
            | DevicePairingResultStatus::AuthenticationFailure
            | DevicePairingResultStatus::AuthenticationNotAllowed => "it refused",
            DevicePairingResultStatus::AuthenticationTimeout => "it did not answer",
            DevicePairingResultStatus::AccessDenied => "Windows did not allow it",
            DevicePairingResultStatus::RemoteDeviceHasAssociation => {
                "it is still tied to another device"
            }
            _ => "Bluetooth gave up",
        }
    }
}

#[cfg(target_os = "linux")]
mod system {
    use super::*;
    use dbus::Path;
    use dbus::arg::{PropMap, RefArg, Variant, prop_cast};
    use dbus::blocking::Connection;
    use dbus::blocking::stdintf::org_freedesktop_dbus::Properties;
    use std::sync::atomic::Ordering;

    const BLUEZ: &str = "org.bluez";
    const ADAPTER: &str = "org.bluez.Adapter1";
    const DEVICE: &str = "org.bluez.Device1";
    const QUICK: Duration = Duration::from_secs(5);
    /// Searching this long, then leaving the radio alone for a bit, keeps music playing.
    const SEARCH_FOR: Duration = Duration::from_secs(10);
    const PAUSE_FOR: Duration = Duration::from_secs(4);

    type Objects = HashMap<Path<'static>, HashMap<String, PropMap>>;

    pub(super) fn run(link: &PairLink) {
        while !link.stop.load(Ordering::SeqCst) {
            // The Bluetooth service can be missing or restarting: start over until it answers.
            if let Err(error) = session(link) {
                super::super::ble::log(&format!("Controller search: {error}"));
            }
            rest(link, Duration::from_secs(5));
        }
    }

    fn objects(bus: &Connection) -> Result<Objects, dbus::Error> {
        let (objects,): (Objects,) = bus.with_proxy(BLUEZ, "/", QUICK).method_call(
            "org.freedesktop.DBus.ObjectManager",
            "GetManagedObjects",
            (),
        )?;
        Ok(objects)
    }

    fn adapter(objects: &Objects) -> Option<Path<'static>> {
        objects.iter().find_map(|(path, faces)| {
            let on = prop_cast::<bool>(faces.get(ADAPTER)?, "Powered").copied();
            (on == Some(true)).then(|| path.clone())
        })
    }

    fn search(bus: &Connection, adapter: &Path<'static>, on: bool) -> Result<(), dbus::Error> {
        let proxy = bus.with_proxy(BLUEZ, adapter, QUICK);
        if on {
            // Low energy devices are already searched for by the Switch 2 side.
            let mut filter = PropMap::new();
            filter.insert(
                "Transport".to_owned(),
                Variant(Box::new("bredr".to_owned())),
            );
            let _: Result<(), _> = proxy.method_call(ADAPTER, "SetDiscoveryFilter", (filter,));
            proxy.method_call(ADAPTER, "StartDiscovery", ())
        } else {
            proxy.method_call(ADAPTER, "StopDiscovery", ())
        }
    }

    fn session(link: &PairLink) -> Result<(), dbus::Error> {
        let bus = Connection::new_system()?;
        let mut tries = Tries::default();
        loop {
            if link.stop.load(Ordering::SeqCst) {
                return Ok(());
            }
            if !link.searching() || link.radio_busy.load(Ordering::SeqCst) {
                rest(link, Duration::from_millis(300));
                continue;
            }
            let Some(adapter) = adapter(&objects(&bus)?) else {
                rest(link, Duration::from_secs(3));
                continue;
            };
            search(&bus, &adapter, true)?;
            let until = Instant::now() + SEARCH_FOR;
            let mut found = None;
            while found.is_none()
                && Instant::now() < until
                && link.searching()
                && !link.radio_busy.load(Ordering::SeqCst)
                && !link.stop.load(Ordering::SeqCst)
            {
                rest(link, Duration::from_millis(600));
                found = candidate(&objects(&bus)?, &adapter, &tries);
            }
            // BlueZ pairs more reliably once this search has ended.
            let _ = search(&bus, &adapter, false);
            if let Some(device) = found {
                let id = device.path.to_string();
                link.begin(&device.name);
                match pair(&bus, &adapter, &device) {
                    Ok(true) => {
                        tries.clear(&id);
                        link.done();
                    }
                    // The old pairing is gone; the controller turns up again as a new one.
                    Ok(false) => {}
                    Err(error) => {
                        tries.failed(&id, Instant::now());
                        link.fail(reason(&error));
                    }
                }
            } else {
                rest(link, PAUSE_FOR);
            }
        }
    }

    struct Found {
        path: Path<'static>,
        name: String,
        paired: bool,
    }

    fn candidate(objects: &Objects, adapter: &Path<'static>, tries: &Tries) -> Option<Found> {
        objects.iter().find_map(|(path, faces)| {
            let device = faces.get(DEVICE)?;
            if !path.starts_with(&format!("{adapter}/")) {
                return None;
            }
            let flag = |name: &str| prop_cast::<bool>(device, name).copied().unwrap_or(false);
            // Only a device heard in the running search has a signal strength.
            if flag("Connected") || flag("Blocked") || prop_cast::<i16>(device, "RSSI").is_none() {
                return None;
            }
            let class = prop_cast::<u32>(device, "Class").copied();
            let name = prop_cast::<String>(device, "Name")
                .or_else(|| prop_cast::<String>(device, "Alias"))
                .cloned()
                .unwrap_or_default();
            // Appearance 0x03C3 and 0x03C4 are the low energy joystick and gamepad.
            let looks = matches!(
                prop_cast::<u16>(device, "Appearance"),
                Some(0x03C3 | 0x03C4)
            );
            if switch2(device) || !(looks || is_controller(&name, class)) {
                return None;
            }
            let paired = flag("Paired");
            // A paired low energy pad calls out whenever it wakes and BlueZ connects it. A
            // classic one only answers a search in pairing mode, so its old pairing is no use.
            if (paired && class.unwrap_or(0) == 0) || !tries.may(path, Instant::now()) {
                return None;
            }
            Some(Found {
                path: path.clone(),
                name: if name.trim().is_empty() {
                    "a controller".to_owned()
                } else {
                    name
                },
                paired,
            })
        })
    }

    /// Switch 2 controllers have their own way in and drop a normal pairing.
    fn switch2(device: &PropMap) -> bool {
        device
            .get("ManufacturerData")
            .and_then(|data| data.0.as_iter())
            .is_some_and(|mut entries| {
                entries.any(|entry| {
                    entry.as_u64()
                        == Some(u64::from(
                            super::super::reports::NINTENDO_BLUETOOTH_MANUFACTURER_ID,
                        ))
                })
            })
    }

    /// False when only the outdated pairing was removed.
    fn pair(bus: &Connection, adapter: &Path<'static>, found: &Found) -> Result<bool, dbus::Error> {
        let device = bus.with_proxy(BLUEZ, &found.path, Duration::from_secs(30));
        if found.paired {
            let joined: Result<(), _> = device.method_call(DEVICE, "Connect", ());
            if joined.is_ok() {
                return Ok(true);
            }
            bus.with_proxy(BLUEZ, adapter, QUICK)
                .method_call::<(), _, _, _>(ADAPTER, "RemoveDevice", (found.path.clone(),))?;
            return Ok(false);
        }
        device.method_call::<(), _, _, _>(DEVICE, "Pair", ())?;
        // Trusted: the controller may connect by itself from now on.
        device.set(DEVICE, "Trusted", true)?;
        let joined: Result<(), _> = device.method_call(DEVICE, "Connect", ());
        if let Err(error) = joined {
            // Many pads connect on their own right after pairing and refuse a second time.
            super::super::ble::log(&format!("{} after pairing: {error}", found.name));
        }
        Ok(true)
    }

    fn reason(error: &dbus::Error) -> &'static str {
        match error.name().unwrap_or_default() {
            name if name.ends_with("AuthenticationTimeout") || name.ends_with("NoReply") => {
                "it did not answer"
            }
            name if name.contains("Authentication") => "it refused",
            name if name.ends_with("ConnectionAttemptFailed")
                || name.ends_with("DoesNotExist")
                || name.ends_with("UnknownObject") =>
            {
                "it left pairing mode"
            }
            _ => "Bluetooth gave up",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_game_controllers_are_paired() {
        // DualSense and Switch Pro, and a joystick, by class of device.
        assert!(is_controller("", Some(0x00_2508)));
        assert!(is_controller("Stick", Some(0x00_0504)));
        // Headphones, a keyboard and a phone, whatever they call themselves.
        assert!(!is_controller("Xbox Controller", Some(0x24_0404)));
        assert!(!is_controller("Keyboard", Some(0x00_2540)));
        assert!(!is_controller("Phone", Some(0x5A_020C)));
        // Low energy devices have a name only.
        assert!(is_controller("Xbox Wireless Controller", None));
        assert!(is_controller("8BitDo Pro 2", Some(0)));
        assert!(!is_controller("Xbox Wireless Headset", None));
        assert!(!is_controller("Living room TV", None));
        assert!(!is_controller("", None));
    }

    #[test]
    fn a_refusing_controller_is_asked_less_often() {
        let start = Instant::now();
        let mut tries = Tries::default();
        assert!(tries.may("pad", start));
        tries.failed("pad", start);
        assert!(!tries.may("pad", start + Duration::from_secs(5)));
        assert!(tries.may("pad", start + Duration::from_secs(8)));
        tries.failed("pad", start);
        assert!(!tries.may("pad", start + Duration::from_secs(8)));
        assert!(tries.may("other", start));
        tries.clear("pad");
        assert!(tries.may("pad", start));
    }

    #[test]
    fn the_status_follows_one_controller() {
        let pair = AutoPair {
            link: Arc::new(PairLink::default()),
        };
        assert_eq!(pair.state(PairState::Ready), PairState::Ready);
        pair.set_enabled(true);
        assert_eq!(pair.state(PairState::Idle), PairState::Searching);
        pair.link.done();
        assert_eq!(pair.state(PairState::Idle), PairState::Searching);
        pair.link.begin("Pad");
        assert_eq!(
            pair.state(PairState::Idle),
            PairState::Pairing("Pad".to_owned())
        );
        pair.link.done();
        assert_eq!(
            pair.state(PairState::Idle),
            PairState::Paired("Pad".to_owned())
        );
        pair.link.begin("Pad");
        pair.link.fail("it refused");
        assert!(pair.note().is_some_and(|note| note.contains("Pad")));
        // A game with a controller connected keeps the radio for itself.
        pair.set_paused(true);
        assert!(!pair.link.searching() && pair.link.enabled());
    }
}
