//! Microphone enumeration. Requires COM on the calling thread.
use windows::Win32::Devices::FunctionDiscovery::{
    PKEY_Device_DeviceDesc, PKEY_Device_EnumeratorName, PKEY_Device_FriendlyName,
};
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    DEVICE_STATE_ACTIVE, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture,
    eCommunications, eMultimedia, eRender,
};
use windows::Win32::System::Com::StructuredStorage::{
    PROPVAR_CHANGE_FLAGS, PROPVARIANT, PropVariantChangeType, PropVariantClear,
    PropVariantToStringAlloc,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ, STGM_READWRITE,
};
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::core::{GUID, HSTRING, PWSTR, Result};

#[derive(Debug, Clone)]
pub struct Endpoint {
    pub id: String,
    pub name: String,
    pub default: bool,
    /// Not attached to a known hardware bus. Vendors invent their own names for software
    /// devices, so hardware is what we recognise, not software.
    pub is_virtual: bool,
}

pub(crate) fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

/// Copies and frees a string allocated by COM.
fn take(p: PWSTR) -> String {
    unsafe {
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

pub(crate) fn id_of(d: &IMMDevice) -> Result<String> {
    Ok(take(unsafe { d.GetId()? }))
}

fn property(d: &IMMDevice, key: &PROPERTYKEY) -> Option<String> {
    unsafe {
        let mut v = d.OpenPropertyStore(STGM_READ).ok()?.GetValue(key).ok()?;
        let s = PropVariantToStringAlloc(&v).ok().map(take);
        let _ = PropVariantClear(&mut v);
        s.filter(|s| !s.is_empty())
    }
}

pub(crate) fn name_of(d: &IMMDevice) -> String {
    property(d, &PKEY_Device_FriendlyName).unwrap_or_else(|| "Microphone".into())
}

/// ID of the default communications microphone.
pub fn default_microphone() -> Result<String> {
    id_of(&unsafe { enumerator()?.GetDefaultAudioEndpoint(eCapture, eCommunications)? })
}

pub(crate) fn open(id: &str) -> Result<IMMDevice> {
    unsafe { enumerator()?.GetDevice(&HSTRING::from(id)) }
}

/// A loopback cable: what is played into `playback` comes out of the `microphone` endpoint.
#[derive(Debug, Clone)]
pub struct Cable {
    pub playback: String,
    pub microphone: String,
    pub name: String,
}

/// Active playback devices, without the cable or Sonar's virtual devices.
pub fn outputs() -> Result<Vec<Endpoint>> {
    let default = default_output().ok();
    let list = unsafe { enumerator()?.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)? };
    (0..unsafe { list.GetCount()? })
        .map(|i| unsafe { list.Item(i) })
        .filter(|d| !matches!(d, Ok(d) if of_cable(d)))
        .map(|d| {
            let d = d?;
            let id = id_of(&d)?;
            let bus = property(&d, &PKEY_Device_EnumeratorName).unwrap_or_default();
            Ok(Endpoint {
                default: Some(&id) == default.as_ref(),
                name: name_of(&d),
                is_virtual: !on_hardware_bus(&bus),
                id,
            })
        })
        .filter(|d| !matches!(d, Ok(d) if d.name.contains("SteelSeries Sonar")))
        .collect()
}

pub fn default_output() -> Result<String> {
    id_of(&unsafe { enumerator()?.GetDefaultAudioEndpoint(eRender, eMultimedia)? })
}

/// True when Windows plays all its sound into this endpoint: other people would hear it.
pub fn is_default_output(id: &str) -> bool {
    default_output().is_ok_and(|default| default == id)
}

/// The hardware ID its driver was installed for. Names can change; this does not.
const CABLE_ID: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa8b865dd_2e3d_4094_ad97_e593a70c75d6),
    pid: 8,
};
/// The part of a name that Windows writes in brackets.
const BRACKETS: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xb3f8fa53_0004_438e_9003_51a46e139bfc),
    pid: 6,
};

fn of_cable(d: &IMMDevice) -> bool {
    property(d, &CABLE_ID).is_some_and(|id| id == "VBAudioVACWDM")
        || name_of(d).ends_with("(VB-Audio Virtual Cable)")
}

/// Playing there would send the sound to other people.
pub fn is_cable(id: &str) -> bool {
    open(id).is_ok_and(|d| of_cable(&d))
}

/// The original name first: the cable may offer a second, 16-channel output.
fn pick<'a>(ours: &'a [(String, String)], original: &str) -> Option<&'a (String, String)> {
    let renamed = ours.iter().find(|d| !d.1.starts_with("CABLE "));
    ours.iter().find(|d| d.1.starts_with(original)).or(renamed)
}

/// Windows does not say which microphone belongs to which output, so the names decide.
pub fn cable() -> Result<Option<Cable>> {
    let list = |flow| -> Result<Vec<(String, String)>> {
        let l = unsafe { enumerator()?.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)? };
        (0..unsafe { l.GetCount()? })
            .map(|i| unsafe { l.Item(i) })
            .filter(|d| !matches!(d, Ok(d) if !of_cable(d)))
            .map(|d| d.and_then(|d| Ok((id_of(&d)?, name_of(&d)))))
            .collect()
    };
    let (outs, ins) = (list(eRender)?, list(eCapture)?);
    let ends = pick(&outs, "CABLE Input").zip(pick(&ins, "CABLE Output"));
    Ok(ends.map(|(playback, mic)| Cable {
        playback: playback.0.clone(),
        microphone: mic.0.clone(),
        name: mic.1.clone(),
    }))
}

/// The cable as other programs list it. Windows always adds something in brackets.
pub const CABLE_NAME: &str = "VoiceGG - Microphone (VoiceGG)";

/// True while the name still shows the driver and not VoiceGG.
pub fn is_unnamed(cable: &str) -> bool {
    cable.ends_with("(VB-Audio Virtual Cable)") || cable == "VoiceGG Microphone (VoiceGG)"
}

/// Named by us once, and Windows has put VB-Audio's bracket back.
pub fn lost_brackets(cable: &str) -> bool {
    cable.starts_with("VoiceGG - Microphone (") && cable != CABLE_NAME
}

/// The kind of text Windows expects here. It also accepts others, and then the device has no name.
fn device_text(text: &str) -> Result<PROPVARIANT> {
    let mut value = PROPVARIANT::default();
    let flags = PROPVAR_CHANGE_FLAGS(0);
    unsafe { PropVariantChangeType(&mut value, &text.into(), flags, VT_LPWSTR)? };
    Ok(value)
}

/// Gives the cable our name in the settings of Windows. The driver is not touched, and
/// reinstalling it brings the original name back.
pub fn name_cable() -> Result<String> {
    let error = |why: &str| windows::core::Error::new(windows::Win32::Foundation::E_FAIL, why);
    let mic = open(&cable()?.ok_or_else(|| error("No cable"))?.microphone)?;
    unsafe {
        let store = mic.OpenPropertyStore(STGM_READWRITE)?;
        store.SetValue(
            &PKEY_Device_DeviceDesc,
            &device_text("VoiceGG - Microphone")?,
        )?;
        store.SetValue(&BRACKETS, &device_text("VoiceGG")?)?;
        store.Commit()?;
    }
    let name = name_of(&mic);
    if name == CABLE_NAME {
        Ok(name)
    } else {
        Err(error("Windows did not keep the name"))
    }
}

pub fn microphones() -> Result<Vec<Endpoint>> {
    let default = default_microphone().ok();
    let list = unsafe { enumerator()?.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)? };
    (0..unsafe { list.GetCount()? })
        .map(|i| {
            let d = unsafe { list.Item(i)? };
            let id = id_of(&d)?;
            let bus = property(&d, &PKEY_Device_EnumeratorName).unwrap_or_default();
            Ok(Endpoint {
                default: Some(&id) == default.as_ref(),
                name: name_of(&d),
                is_virtual: !on_hardware_bus(&bus),
                id,
            })
        })
        // Sonar's virtual devices are never used, neither as input nor as output.
        .filter(|d| !matches!(d, Ok(d) if d.name.contains("SteelSeries Sonar")))
        .collect()
}

fn on_hardware_bus(bus: &str) -> bool {
    let bus = bus.to_uppercase();
    ["USB", "HDAUDIO", "INTELAUDIO", "PCI", "ACPI", "SOUNDWIRE"].contains(&bus.as_str())
        || bus.starts_with("BTH")
}

#[cfg(test)]
mod tests {
    use super::on_hardware_bus;

    #[test]
    fn recognises_hardware_and_distrusts_the_rest() {
        assert!(
            ["USB", "hdaudio", "BTHENUM", "BTHHFENUM"]
                .iter()
                .all(|b| on_hardware_bus(b))
        );
        assert!(
            ["ROOT", "SWD", "SomeVendorBus", ""]
                .iter()
                .all(|b| !on_hardware_bus(b))
        );
    }

    #[test]
    fn the_new_name_is_written_as_windows_expects() {
        let value = super::device_text(super::CABLE_NAME).unwrap();
        assert_eq!(unsafe { value.Anonymous.Anonymous.vt }, super::VT_LPWSTR);
        assert_eq!(value.to_string(), super::CABLE_NAME);
    }

    #[test]
    fn a_renamed_cable_is_still_found() {
        let list = |names: &[&str]| -> Vec<(String, String)> {
            names
                .iter()
                .map(|n| (n.to_string(), n.to_string()))
                .collect()
        };
        let mics = list(&[super::CABLE_NAME]);
        assert_eq!(super::pick(&mics, "CABLE Output"), Some(&mics[0]));
        let outs = list(&[
            "CABLE In 16 Ch (VB-Audio Virtual Cable)",
            "CABLE Input (VB-Audio Virtual Cable)",
        ]);
        assert_eq!(super::pick(&outs, "CABLE Input"), Some(&outs[1]));
        assert_eq!(super::pick(&outs[..1], "CABLE Input"), None);
        assert!(super::is_unnamed(&outs[1].1) && !super::is_unnamed(&mics[0].1));
    }
}
