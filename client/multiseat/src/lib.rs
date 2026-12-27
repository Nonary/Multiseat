//! Recommendations are data from a pinned peer. Only linked, locally enabled
//! providers can turn a known contract into a launch action.
#![forbid(unsafe_code)]
use moonlight_launch_sdk::{
    Config, Feature, LibraryRow, Module, Placement, Plan, Result, Retry, Route, Setting, Target,
    WindowLayout,
};

pub const MODULE: Module = Module {
    id: "core.multiseat",
    name: "Multiseat",
    contract: "multiseat/1",
    version: env!("CARGO_PKG_VERSION"),
    fields: Some(Multiseat::settings),
    argument_prefix: "--seat=",
    library_row: Some(Multiseat::library),
    prepare: Multiseat::prepare,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Seat {
    Console,
    Isolated,
}

impl Seat {
    pub fn path(self, resume: bool) -> &'static str {
        match (self, resume) {
            (Self::Console, false) => "seat-v1/console/launch",
            (Self::Console, true) => "seat-v1/console/resume",
            (Self::Isolated, false) => "seat-v1/isolated/launch",
            (Self::Isolated, true) => "seat-v1/isolated/resume",
        }
    }

    fn route(self, managed: bool, automatic: bool) -> Route {
        // Only automatic Play can wait for Windows to finish retiring a worker.
        Route {
            path: match self {
                Seat::Isolated => |resume| Seat::Isolated.path(resume),
                Seat::Console => |resume| Seat::Console.path(resume),
            },
            launch_timeout: managed.then_some(std::time::Duration::from_secs(85)),
            resume_key: managed.then_some("parallel"),
            busy_message: if managed {
                "The independent Windows desktop is unavailable or busy. The console is unchanged."
            } else {
                "That desktop is busy or its paused game belongs to another device. No stream was replaced."
            },
            retry: (managed && automatic).then_some(Retry {
                stage: "Waiting for the previous isolated session to close…",
                delays_secs: &[4, 5],
            }),
        }
    }

    fn placement(self) -> Placement {
        std::sync::Arc::new(move |area, mode| {
            let half = area.0 / 2;
            let width = half.saturating_sub(16).min(mode.0).max(1);
            let height = (width * mode.1 / mode.0).max(1);
            let (title, offset) = match self {
                Self::Console => ("Tsuki · console", 0),
                Self::Isolated => ("Tsuki · isolated", half),
            };
            WindowLayout {
                title,
                width,
                height,
                x: offset + half.saturating_sub(width) / 2,
                y: area.1.saturating_sub(height) / 2,
            }
        })
    }
}

struct Multiseat;
impl Multiseat {
    fn settings() -> Vec<Setting> {
        vec![
            Setting {
                key: "enabled".into(),
                label: "Enable Multiseat".into(),
                help: "Show session choices on paired Amaterasu PCs. Managed sessions use the console pairing. Reopen the library after saving.".into(),
                kind: "boolean".into(), default: false.into(), min: None, max: None, choices: vec![],
            },
            Setting {
                key: "port".into(),
                label: "Legacy isolated desktop port".into(),
                help: "Only for older hosts with two independent pairings. Managed sessions use the console directly.".into(),
                kind: "integer".into(), default: 48189.into(), min: Some(1029), max: Some(65514), choices: vec![],
            }
        ]
    }

    fn port(config: &Config) -> Result<Option<u16>> {
        Ok(config
            .get("enabled")
            .and_then(|v| v.as_bool())
            .ok_or("Invalid Multiseat setting")?
            .then_some(
                config
                    .get("port")
                    .and_then(|v| v.as_u64())
                    .ok_or("Invalid Multiseat port")?
                    .try_into()?,
            ))
    }

    fn advertised(features: &[Feature]) -> Result<Option<Seat>> {
        let Some(f) = features
            .iter()
            .find(|f| f.id == "multiseat" && f.provider == "multiuser")
        else {
            return Ok(None);
        };
        if f.client == MODULE.id && f.version == 1 {
            match f.capability.as_str() {
                "console" => return Ok(Some(Seat::Console)),
                "isolated" => return Ok(Some(Seat::Isolated)),
                _ => (),
            }
        }
        Err("Unsupported Multiseat plugin or version".into())
    }

    // A separate, versioned capability is required on both discovery and
    // preflight. Older shared-console hosts must never qualify by accident.
    fn managed(features: &[Feature]) -> bool {
        features.iter().any(|f| {
            f.provider == "multiuser"
                && f.id == "multiseat-managed"
                && f.client == MODULE.id
                && f.version == 1
                && f.capability == "session-worker"
        })
    }

    // Version 2 multiplexes two streams in the same interactive desktop.
    // Older hosts incorrectly advertised this as an isolated session.
    fn console_only(features: &[Feature]) -> bool {
        features.iter().any(|f| {
            f.provider == "multiuser"
                && f.id == "multiseat-local"
                && f.client == MODULE.id
                && f.version == 2
        })
    }

    fn unavailable(features: &[Feature]) -> &'static str {
        let status = features
            .iter()
            .find(|f| {
                f.provider == "multiuser"
                    && f.id == "multiseat-local"
                    && f.client == MODULE.id
                    && f.version == 2
            })
            .map(|f| f.capability.as_str());
        match status {
            Some("profile-unbound") => "This pairing has no managed Windows profile.",
            Some("profile-invalid") => {
                "The host could not verify the managed Windows profile for this pairing."
            }
            Some("session-inactive") => {
                "The paired device has no active Windows session separate from the console."
            }
            Some("session-ambiguous") => {
                "Several Windows sessions match the paired device. No desktop was selected."
            }
            Some("session-unavailable") => "The host could not verify Windows session ownership.",
            Some("display-unverified") => {
                "The paired Windows session has no verified exclusive display worker."
            }
            _ => {
                "This host shares the Windows console. A separate Windows session is required for isolation."
            }
        }
    }

    fn library(features: &[Feature], current: u16, config: Option<&Config>) -> Option<LibraryRow> {
        let ready = |status| Some(LibraryRow::Ready(format!("multiseat {status} 0")));
        match Self::advertised(features) {
            Ok(None) => return None,
            Err(_) => return ready("unsupported"),
            Ok(Some(Seat::Isolated)) => return ready("isolated"),
            Ok(Some(Seat::Console)) => (),
        }
        let port = match config
            .ok_or_else(|| "Settings unavailable".into())
            .and_then(Self::port)
        {
            Ok(Some(port)) => port,
            Ok(None) => return ready("disabled"),
            Err(_) => return ready("unavailable"),
        };
        if Self::managed(features) {
            return ready("local");
        }
        if Self::console_only(features) {
            return ready("console-only");
        }
        if current == port {
            return Some(LibraryRow::Ready(format!("multiseat conflict {port}")));
        }
        Some(LibraryRow::PairedPort {
            port,
            render: |port, peer| {
                let status = match peer {
                    Ok(None) => "unpaired",
                    Ok(Some(features)) if Self::isolated(&features).is_ok() => "ready",
                    Ok(Some(_)) => "incompatible",
                    Err(_) => "offline",
                };
                format!("multiseat {status} {port}")
            },
        })
    }

    fn console(features: &[Feature]) -> Result<()> {
        if Self::advertised(features)? != Some(Seat::Console) {
            return Err("The selected console no longer offers Multiseat".into());
        }
        Ok(())
    }

    fn isolated(features: &[Feature]) -> Result<()> {
        if Self::advertised(features)? != Some(Seat::Isolated) {
            return Err("The selected desktop no longer offers this session".into());
        }
        Ok(())
    }

    fn managed_console(features: &[Feature]) -> Result<()> {
        Self::console(features)?;
        if !Self::managed(features) {
            return Err(Self::unavailable(features).into());
        }
        Ok(())
    }

    fn legacy_console(features: &[Feature]) -> Result<()> {
        Self::console(features)?;
        if Self::console_only(features) {
            return Err(Self::unavailable(features).into());
        }
        Ok(())
    }

    fn prepare(value: &str, current: u16, config: &Config, automatic: bool) -> Result<Plan> {
        let port = Self::port(config)?
            .ok_or("Multiseat is disabled. Enable it in Plugins and reopen the library.")?;
        let (seat, mut plan) = match value {
            "console" => (
                Seat::Console,
                Plan::new(Seat::Console.route(false, automatic), Self::console),
            ),
            "isolated" => {
                let mut plan =
                    Plan::new(Seat::Isolated.route(true, automatic), Self::managed_console);
                plan.target = Target::Status {
                    path: "seat-v1/isolated/serverinfo",
                    source: Self::managed_console,
                };
                (Seat::Isolated, plan)
            }
            _ if value == format!("isolated:{port}") && current != port => {
                let mut plan = Plan::new(Seat::Isolated.route(false, automatic), Self::isolated);
                plan.target = Target::PairedPort {
                    port,
                    source: Self::legacy_console,
                };
                (Seat::Isolated, plan)
            }
            _ => return Err("Isolated desktop settings changed. Reopen the library.".into()),
        };
        plan.foreground_only = true;
        plan.local_audio = Some(if matches!(plan.target, Target::Status { .. }) {
            "Isolated desktop sound is available only on the client."
        } else {
            "Local audio is unavailable. Multiseat cannot switch to host speakers."
        });
        plan.placement = cfg!(target_os = "macos").then(|| seat.placement());
        Ok(plan)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_automatic_managed_play_retries_busy() {
        let route = Seat::Isolated.route(true, true);
        assert_eq!(route.resume_key, Some("parallel"));
        assert_eq!(route.launch_timeout.unwrap().as_secs(), 85);
        assert_eq!(route.retry.unwrap().delays_secs, &[4, 5]);
        assert!(Seat::Isolated.route(true, false).retry.is_none());
        for seat in [Seat::Console, Seat::Isolated] {
            let other = seat.route(false, true);
            assert!(
                other.retry.is_none()
                    && other.resume_key.is_none()
                    && other.launch_timeout.is_none()
            );
        }
    }

    #[test]
    fn selected_seat_places_windows_on_opposite_sides() {
        let layout = |seat: Seat| seat.placement()((1920, 1080), (1920, 1080));
        let left = layout(Seat::Console);
        let right = layout(Seat::Isolated);
        assert!(left.x + left.width <= 960 && right.x >= 960);
        assert_eq!((left.y, left.height), (right.y, right.height));
        assert_ne!(left.title, right.title);
    }

    #[test]
    fn only_known_compatible_recommendations_are_actionable() {
        let feature = |id: &str, capability: &str, version| Feature {
            provider: "multiuser".into(),
            id: id.into(),
            client: MODULE.id.into(),
            version,
            capability: capability.into(),
        };
        let console = feature("multiseat", "console", 1);
        let managed = feature("multiseat-managed", "session-worker", 1);
        let project = MODULE.library_row.unwrap();
        let mut config = Config::from([
            ("enabled".into(), false.into()),
            ("port".into(), 48189.into()),
        ]);
        let source = std::slice::from_ref(&console);
        assert!(
            matches!(project(source, 47989, Some(&config)), Some(LibraryRow::Ready(row)) if row == "multiseat disabled 0")
        );
        config.insert("enabled".into(), true.into());
        assert!(
            matches!(project(&[console.clone(),managed.clone()],47989,Some(&config)), Some(LibraryRow::Ready(row)) if row == "multiseat local 0")
        );
        let Some(LibraryRow::PairedPort { port, render }) = project(source, 47989, Some(&config))
        else {
            panic!("expected legacy pairing lookup")
        };
        assert_eq!(port, 48189);
        assert_eq!(render(port, Ok(None)), "multiseat unpaired 48189");
        assert_eq!(
            render(port, Err("unavailable".into())),
            "multiseat offline 48189"
        );
        assert_eq!(
            render(port, Ok(Some(vec![console.clone()]))),
            "multiseat incompatible 48189"
        );
        assert_eq!(
            render(port, Ok(Some(vec![feature("multiseat", "isolated", 1)]))),
            "multiseat ready 48189"
        );
        assert!(Multiseat::managed_console(&[console.clone(), managed.clone()]).is_ok());
        for capability in [
            "isolated",
            "console-only",
            "session-inactive",
            "display-unverified",
        ] {
            let shared = [console.clone(), feature("multiseat-local", capability, 2)];
            assert!(Multiseat::legacy_console(&shared).is_err());
            let error = Multiseat::managed_console(&shared).unwrap_err();
            if capability == "session-inactive" {
                assert!(error.to_string().contains("no active Windows session"));
            }
        }
        for bad in [
            Feature {
                capability: "isolated".into(),
                ..managed.clone()
            },
            Feature {
                provider: "other".into(),
                ..managed.clone()
            },
            Feature {
                client: "foreign".into(),
                ..managed.clone()
            },
            Feature {
                version: 2,
                ..managed
            },
        ] {
            assert!(Multiseat::managed_console(&[console.clone(), bad]).is_err());
        }
        for wrong in [
            Feature {
                client: "foreign".into(),
                ..console.clone()
            },
            Feature {
                capability: "unknown".into(),
                ..console.clone()
            },
            Feature {
                version: 2,
                ..console.clone()
            },
        ] {
            assert!(Multiseat::advertised(&[wrong]).is_err());
        }
        assert_eq!(
            Multiseat::advertised(&[Feature {
                provider: "other".into(),
                ..console
            }])
            .unwrap(),
            None
        );
    }
}
