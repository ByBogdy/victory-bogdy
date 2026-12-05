//! The small-card profile: what a card with 8 GB of its own memory or less
//! gets by default, and the words for a player whose card ran out of memory.
//!
//! A player's 8 GB-class card (a budget of 6,279 MB from the system) stood at
//! 104 % of its budget with the texture queue shut all the while: what fills
//! the card there is made with no room test (textures drawn through tables,
//! render targets, card copies of title buffers), and the sweep lets go only
//! of copies no descriptor slot shows. The system then moves the card's
//! memory into the PC's, the frame takes 170 ms, and a command list's reset
//! fails for want of memory. The switches that give memory back in that state
//! exist already and are opt-in, because a card with 12 GB or more hardly
//! reaches its budget: here they become the default of small cards alone.
//!
//! `VICTORY_SMALL_CARD=0` leaves a small card as before, `=1` (or `8`) and
//! `=6` give any card the profile of that class; unset or `auto`: by the
//! card's own memory. A switch of the profile that is set already keeps its
//! value, so each one can still be chosen alone.

/// The card's class by its own memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    /// 6 GB of its own or less.
    Six,
    /// More than that, up to 8 GB.
    Eight,
}

/// What `VICTORY_SMALL_CARD` asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ask {
    /// By the card's memory.
    Auto,
    /// No profile, whatever the card.
    Off,
    /// This class's profile, whatever the card.
    Forced(Class),
}

const MIB: u64 = 1 << 20;

/// The most memory of its own a card of the 6 GB class reports, and one of
/// the 8 GB class (a card reports a little under or exactly its nominal size:
/// 8,176 MB for 8 GB). A 10 GB card is in neither.
const SIX_OWN: u64 = 6656 * MIB;
const EIGHT_OWN: u64 = 8704 * MIB;

/// The same by the system's budget, for a card whose own memory is not known
/// (0): the budget of an idle desktop is some nine tenths of the card.
const SIX_BUDGET: u64 = 5632 * MIB;
const EIGHT_BUDGET: u64 = 7680 * MIB;

/// `VICTORY_SMALL_CARD`'s value read: anything but `0`/`off`, `1`/`on`/`8`
/// and `6` is `auto`.
pub(crate) fn ask_of(value: Option<&str>) -> Ask {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off") => Ask::Off,
        Some("1" | "on" | "8") => Ask::Forced(Class::Eight),
        Some("6") => Ask::Forced(Class::Six),
        _ => Ask::Auto,
    }
}

/// The class of a card with `own` bytes of its own memory (0: not known)
/// and the system's `budget` for this process; `None`: not a small card.
/// The budget decides only when the card's own memory is not known: a 16 GB
/// card whose budget other programs have taken down is not a small card.
pub(crate) fn class_of(own: u64, budget: Option<u64>) -> Option<Class> {
    let (size, six, eight) = match (own, budget) {
        (0, Some(budget)) if budget > 0 => (budget, SIX_BUDGET, EIGHT_BUDGET),
        (0, _) => return None,
        (own, _) => (own, SIX_OWN, EIGHT_OWN),
    };
    if size <= six {
        Some(Class::Six)
    } else if size <= eight {
        Some(Class::Eight)
    } else {
        None
    }
}

/// The class whose profile applies: what was asked, or the card's.
pub(crate) fn chosen(ask: Ask, own: u64, budget: Option<u64>) -> Option<Class> {
    match ask {
        Ask::Off => None,
        Ask::Forced(class) => Some(class),
        Ask::Auto => class_of(own, budget),
    }
}

/// The switches a class's profile turns on, with their values. All of them
/// exist and are off by default (see each one's own words):
/// - `VICTORY_SLOT_EVICT`: over its upper line the idle host copies of
///   textures go although a table's slot shows them, down to its lower line
///   (the only thing that lets go of a copy a slot shows);
/// - `VICTORY_COMPACT_SPARSE`: over the budget the idle textures of sparse
///   texture blocks go, so that whole blocks go back to the card;
/// - `VICTORY_ROOM_REAL`: no room for new textures within 256 MB of the
///   budget, whatever lies free in texture blocks;
/// - `VICTORY_RESTING_NOT_ROOM`: the sweep does not count pieces still
///   resting as room, and lets more idle copies go;
/// - `VICTORY_SMALL_WHEN_FULL`: a texture that waits for room is shown from
///   its small levels meanwhile, blurred instead of black.
///
/// The lines of the slot eviction are lower on a 6 GB card, where one burst
/// of render targets is a larger share of the budget.
pub(crate) fn settings(class: Class) -> &'static [(&'static str, &'static str)] {
    match class {
        Class::Eight => &[
            ("VICTORY_SLOT_EVICT", "1"),
            ("VICTORY_SLOT_EVICT_PERCENT", "90"),
            ("VICTORY_SLOT_EVICT_LOW_PERCENT", "82"),
            ("VICTORY_COMPACT_SPARSE", "1"),
            ("VICTORY_ROOM_REAL", "1"),
            ("VICTORY_RESTING_NOT_ROOM", "1"),
            ("VICTORY_SMALL_WHEN_FULL", "1"),
        ],
        Class::Six => &[
            ("VICTORY_SLOT_EVICT", "1"),
            ("VICTORY_SLOT_EVICT_PERCENT", "88"),
            ("VICTORY_SLOT_EVICT_LOW_PERCENT", "80"),
            ("VICTORY_COMPACT_SPARSE", "1"),
            ("VICTORY_ROOM_REAL", "1"),
            ("VICTORY_RESTING_NOT_ROOM", "1"),
            ("VICTORY_SMALL_WHEN_FULL", "1"),
        ],
    }
}

/// Of a profile's `settings`, those to set and those kept as they are:
/// `is_set` says whether a switch has a value already (the player's, or a
/// comparison set's).
pub(crate) fn to_set(
    settings: &[(&'static str, &'static str)],
    is_set: impl Fn(&str) -> bool,
) -> (Vec<(&'static str, &'static str)>, Vec<&'static str>) {
    let mut set = Vec::new();
    let mut kept = Vec::new();
    for &(key, value) in settings {
        if is_set(key) {
            kept.push(key);
        } else {
            set.push((key, value));
        }
    }
    (set, kept)
}

/// Whether a failure's text says the host was out of memory
/// (`E_OUTOFMEMORY`, as `windows::core::Error` prints it).
pub(crate) fn says_out_of_memory(text: &str) -> bool {
    text.to_ascii_uppercase().contains("0X8007000E")
}

/// What a player is told when the run ends for want of memory, with the
/// card's numbers if the system gave them (`video`: budget and use of the
/// card's own memory, then of the PC's shared with it, in bytes).
pub(crate) fn out_of_memory_advice(video: Option<[u64; 4]>) -> String {
    let mut text = String::from(
        "The graphics card ran out of memory: it is too small for the picture chosen.",
    );
    if let Some([budget, used, shared_budget, shared_used]) = video {
        text.push_str(&format!(
            " Windows gives this game {} MB of the card and {} MB were in use; of the PC's memory shared with the card {} MB of {} MB.",
            budget >> 20,
            used >> 20,
            shared_used >> 20,
            shared_budget >> 20
        ));
    }
    text.push_str(
        " To play on this card: choose the Series S picture, AMD FSR at performance, switch frame \
         generation and ray tracing off, lower the texture room, and close other programs that use \
         the card (browsers, recorders, overlays) before starting.",
    );
    text
}

/// Applies the profile for the card that plays, once, before the runtime's
/// threads start: sets the switches of [`settings`] that have no value yet
/// and says so in the log. Nothing on a card that is not small, or with
/// `VICTORY_SMALL_CARD=0`.
#[cfg(windows)]
pub fn apply() {
    use windows::Win32::Graphics::Dxgi::{
        DXGI_MEMORY_SEGMENT_GROUP_LOCAL, DXGI_QUERY_VIDEO_MEMORY_INFO, IDXGIAdapter3,
    };
    use windows::core::Interface;
    static DONE: std::sync::Once = std::sync::Once::new();
    DONE.call_once(|| {
        let ask = ask_of(std::env::var("VICTORY_SMALL_CARD").ok().as_deref());
        if ask == Ask::Off {
            tracing::info!("small-card profile: off (VICTORY_SMALL_CARD=0)");
            return;
        }
        // The card the host device is made on (`crate::host` takes the same).
        let card = victory_shader::emit::host::hardware_adapter();
        let own = card.as_ref().map_or(0, |(_, _, own)| *own);
        let budget = card.as_ref().and_then(|(adapter, ..)| {
            let adapter: IDXGIAdapter3 = adapter.cast().ok()?;
            let mut info = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            // SAFETY: a plain query that fills our structure.
            unsafe { adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut info) }
                .ok()?;
            Some(info.Budget)
        });
        let Some(class) = chosen(ask, own, budget) else {
            return;
        };
        let (set, kept) = to_set(settings(class), |key| std::env::var_os(key).is_some());
        for (key, value) in &set {
            // SAFETY: Windows supports process environment updates, and this
            // runs before the GPU and runtime threads are started.
            unsafe { std::env::set_var(key, value) };
        }
        let said: Vec<String> = set.iter().map(|(k, v)| format!("{k}={v}")).collect();
        tracing::info!(
            "small-card profile on ({}): the card has {} MB of its own and a budget of {} MB; set: {}; kept as they were: {} \
             (VICTORY_SMALL_CARD=0 switches the profile off, =6 or =8 chooses it)",
            match (class, ask) {
                (Class::Six, Ask::Auto) => "6 GB class, by the card",
                (Class::Eight, Ask::Auto) => "8 GB class, by the card",
                (Class::Six, _) => "6 GB class, asked for",
                (Class::Eight, _) => "8 GB class, asked for",
            },
            own >> 20,
            budget.map_or("unknown".to_owned(), |b| (b >> 20).to_string()),
            if said.is_empty() {
                "nothing".to_owned()
            } else {
                said.join(", ")
            },
            if kept.is_empty() {
                "none".to_owned()
            } else {
                kept.join(", ")
            },
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;

    #[test]
    fn cards_of_12_gb_and_more_are_never_small() {
        for own in [10 * GIB, 12 * GIB, 16 * GIB, 16_304 * MIB, 24 * GIB] {
            // Whatever the budget: other programs may have taken it down.
            for budget in [None, Some(4 * GIB), Some(6279 * MIB), Some(own)] {
                assert_eq!(class_of(own, budget), None, "{own} {budget:?}");
                assert_eq!(chosen(Ask::Auto, own, budget), None);
            }
        }
    }

    #[test]
    fn cards_are_classed_by_their_own_memory() {
        // What 8 GB and 6 GB cards report, a little under or at the nominal size.
        for own in [8176 * MIB, 8 * GIB, 7 * GIB + 1] {
            assert_eq!(class_of(own, Some(6279 * MIB)), Some(Class::Eight), "{own}");
        }
        for own in [6 * GIB, 6128 * MIB, 4 * GIB, 512 * MIB] {
            assert_eq!(class_of(own, Some(3 * GIB)), Some(Class::Six), "{own}");
        }
        // The report's card: an 8 GB-class card with a budget of 6,279 MB.
        assert_eq!(
            chosen(Ask::Auto, 8176 * MIB, Some(6279 * MIB)),
            Some(Class::Eight)
        );
    }

    #[test]
    fn an_unknown_size_is_classed_by_the_budget() {
        assert_eq!(class_of(0, None), None);
        assert_eq!(class_of(0, Some(0)), None);
        assert_eq!(class_of(0, Some(5 * GIB)), Some(Class::Six));
        assert_eq!(class_of(0, Some(6279 * MIB)), Some(Class::Eight));
        assert_eq!(class_of(0, Some(11 * GIB)), None);
    }

    #[test]
    fn the_switch_is_read() {
        assert_eq!(ask_of(None), Ask::Auto);
        assert_eq!(ask_of(Some("auto")), Ask::Auto);
        assert_eq!(ask_of(Some("")), Ask::Auto);
        assert_eq!(ask_of(Some("0")), Ask::Off);
        assert_eq!(ask_of(Some(" OFF ")), Ask::Off);
        assert_eq!(ask_of(Some("1")), Ask::Forced(Class::Eight));
        assert_eq!(ask_of(Some("8")), Ask::Forced(Class::Eight));
        assert_eq!(ask_of(Some("6")), Ask::Forced(Class::Six));
    }

    #[test]
    fn the_switch_decides_over_the_card() {
        assert_eq!(chosen(Ask::Off, 6 * GIB, Some(5 * GIB)), None);
        assert_eq!(
            chosen(Ask::Forced(Class::Six), 16 * GIB, Some(15 * GIB)),
            Some(Class::Six)
        );
        assert_eq!(
            chosen(Ask::Forced(Class::Eight), 0, None),
            Some(Class::Eight)
        );
    }

    #[test]
    fn a_profile_holds_lines_the_slot_eviction_takes() {
        for class in [Class::Six, Class::Eight] {
            let get = |key: &str| {
                settings(class)
                    .iter()
                    .find(|(k, _)| *k == key)
                    .map(|(_, v)| v.parse::<u64>().unwrap())
            };
            let high = get("VICTORY_SLOT_EVICT_PERCENT").unwrap();
            let low = get("VICTORY_SLOT_EVICT_LOW_PERCENT").unwrap();
            // `resource::slot_evict_settings` clamps to these.
            assert!((50..=97).contains(&high), "{high}");
            assert!((40..high).contains(&low), "{low}");
            assert_eq!(get("VICTORY_SLOT_EVICT"), Some(1));
            // Every switch once, all of the runtime's own names.
            let mut keys: Vec<&str> = settings(class).iter().map(|(k, _)| *k).collect();
            assert!(keys.iter().all(|k| k.starts_with("VICTORY_")));
            keys.sort_unstable();
            let n = keys.len();
            keys.dedup();
            assert_eq!(keys.len(), n);
        }
        // Earlier on the smaller card.
        let high = |class| {
            settings(class)
                .iter()
                .find(|(k, _)| *k == "VICTORY_SLOT_EVICT_PERCENT")
                .unwrap()
                .1
                .parse::<u64>()
                .unwrap()
        };
        assert!(high(Class::Six) < high(Class::Eight));
    }

    #[test]
    fn a_switch_set_already_keeps_its_value() {
        let (set, kept) = to_set(settings(Class::Eight), |key| {
            key == "VICTORY_SLOT_EVICT" || key == "VICTORY_SMALL_WHEN_FULL"
        });
        assert_eq!(kept, ["VICTORY_SLOT_EVICT", "VICTORY_SMALL_WHEN_FULL"]);
        assert!(set.iter().all(|(k, _)| !kept.contains(k)));
        assert_eq!(set.len() + kept.len(), settings(Class::Eight).len());
        let (set, kept) = to_set(settings(Class::Six), |_| false);
        assert!(kept.is_empty());
        assert_eq!(set, settings(Class::Six));
    }

    #[test]
    fn out_of_memory_is_told_apart_and_explained() {
        assert!(says_out_of_memory(
            "a host command list did not reset (Not enough memory resources are available to complete this operation. (0x8007000E))"
        ));
        assert!(!says_out_of_memory(
            "a host command list did not reset (The GPU device instance has been suspended. (0x887A0005))"
        ));
        let text = out_of_memory_advice(Some([6279 * MIB, 6531 * MIB, 7416 * MIB, 7657 * MIB]));
        assert!(
            text.contains("6279 MB of the card and 6531 MB were in use"),
            "{text}"
        );
        assert!(text.contains("7657 MB of 7416 MB"), "{text}");
        assert!(text.contains("Series S"), "{text}");
        assert!(text.contains("frame generation"), "{text}");
        // Without the system's numbers: the advice alone.
        let plain = out_of_memory_advice(None);
        assert!(
            plain.contains("Series S") && !plain.contains(" MB"),
            "{plain}"
        );
    }
}
