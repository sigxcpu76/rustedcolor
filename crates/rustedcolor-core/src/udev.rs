use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UdevRuleKind {
    UsbHid {
        name: &'static str,
        vid: Option<u16>,
        pid: Option<u16>,
    },
    Custom {
        name: &'static str,
        rule: &'static str,
    },
}

pub type UdevRuleEntry = UdevRuleKind;

/// Normalize a detector name into an OpenRGB udev `TAG+=` identifier.
/// Matches `UdevDeviceNameToTag` in upstream `DetectionManager.cpp`:
/// spaces become `_`, and non-alphanumeric characters are stripped.
pub fn udev_device_name_to_tag(device_name: &str) -> String {
    let mut out = String::with_capacity(device_name.len());
    for ch in device_name.chars() {
        if ch == ' ' {
            out.push('_');
        } else if ch.is_ascii_alphanumeric() {
            out.push(ch);
        }
    }
    out
}

/// Apply normalized device-name tag to any non-`uaccess` `TAG+="..."` inside a custom udev rule.
pub fn apply_device_name_tag_to_rule(rule: &str, device_name_tag: &str) -> String {
    let tag_prefix = "TAG+=\"";
    let mut out = String::with_capacity(rule.len() + 16);
    let mut pos = 0usize;

    while pos < rule.len() {
        let Some(rel_start) = rule[pos..].find(tag_prefix) else {
            out.push_str(&rule[pos..]);
            break;
        };
        let tag_start = pos + rel_start;
        let value_start = tag_start + tag_prefix.len();
        let Some(rel_end) = rule[value_start..].find('"') else {
            out.push_str(&rule[pos..]);
            break;
        };
        let value_end = value_start + rel_end;
        let tag_value = &rule[value_start..value_end];

        out.push_str(&rule[pos..value_start]);
        if tag_value != "uaccess" && tag_value != device_name_tag {
            out.push_str(device_name_tag);
        } else {
            out.push_str(tag_value);
        }
        out.push('"');
        pos = value_end + 1;
    }

    out
}

/// Generate an OpenRGB `60-openrgb.rules` compatible udev rules file from registered entries.
pub fn generate_udev_rules(entries: &[UdevRuleEntry]) -> String {
    let mut out = String::new();
    let _ = writeln!(
        out,
        "#---------------------------------------------------------------#"
    );
    let _ = writeln!(
        out,
        "#  OpenRGB / RustedColor udev rules                             #"
    );
    let _ = writeln!(
        out,
        "#---------------------------------------------------------------#"
    );
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "#---------------------------------------------------------------#"
    );
    let _ = writeln!(
        out,
        "#  User I2C/SMBus Access                                        #"
    );
    let _ = writeln!(
        out,
        "#---------------------------------------------------------------#"
    );
    let _ = writeln!(out, "KERNEL==\"i2c-[0-99]*\", TAG+=\"uaccess\"");
    let _ = writeln!(out);
    let _ = writeln!(
        out,
        "#---------------------------------------------------------------#"
    );
    let _ = writeln!(
        out,
        "#  Super I/O Access                                             #"
    );
    let _ = writeln!(
        out,
        "#---------------------------------------------------------------#"
    );
    let _ = writeln!(out, "KERNEL==\"port\", TAG+=\"uaccess\"");
    let _ = writeln!(out);

    let mut groups: BTreeMap<&'static str, Vec<(Option<u16>, Option<u16>)>> = BTreeMap::new();
    let mut custom_rules: Vec<(&'static str, &'static str)> = Vec::new();
    let mut seen_custom: HashSet<(&'static str, &'static str)> = HashSet::new();

    for entry in entries {
        match *entry {
            UdevRuleKind::UsbHid { name, vid, pid } => {
                if vid.is_none() && pid.is_none() {
                    continue;
                }
                let list = groups.entry(name).or_default();
                if !list.contains(&(vid, pid)) {
                    list.push((vid, pid));
                }
            }
            UdevRuleKind::Custom { name, rule } => {
                if seen_custom.insert((name, rule)) {
                    custom_rules.push((name, rule));
                }
            }
        }
    }

    for (name, vid_pids) in groups {
        let _ = writeln!(
            out,
            "#---------------------------------------------------------------#"
        );
        let _ = writeln!(out, "#  {name}");
        let _ = writeln!(
            out,
            "#---------------------------------------------------------------#"
        );
        let tag = udev_device_name_to_tag(name);
        for (vid, pid) in vid_pids {
            let _ = write!(out, "SUBSYSTEMS==\"usb|hidraw\", ");
            if let Some(v) = vid {
                let _ = write!(out, "ATTRS{{idVendor}}==\"{v:04x}\", ");
            }
            if let Some(p) = pid {
                let _ = write!(out, "ATTRS{{idProduct}}==\"{p:04x}\", ");
            }
            let _ = writeln!(out, "TAG+=\"uaccess\", TAG+=\"{tag}\"");
        }
        let _ = writeln!(out);
    }

    for (name, rule) in custom_rules {
        let _ = writeln!(
            out,
            "#---------------------------------------------------------------#"
        );
        let _ = writeln!(out, "#  {name}");
        let _ = writeln!(
            out,
            "#---------------------------------------------------------------#"
        );
        let tag = udev_device_name_to_tag(name);
        let _ = writeln!(out, "{}", apply_device_name_tag_to_rule(rule, &tag));
        let _ = writeln!(out);
    }

    out
}
