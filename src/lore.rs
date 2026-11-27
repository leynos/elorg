//! Soviet PDP-11 clone lore, characters, chain spell callouts, and hardware tiers.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CharacterId {
    Beka, // Elektronika BK-0010-01
    Dvk,  // Elektronika DVK-3M / SM-4
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expression {
    Neutral,
    Happy,
    Attack,
    Panic,
    Victory,
    Defeat,
}

pub struct CharacterInfo {
    pub name: &'static str,
    pub model_tag: &'static str,
    pub cpu_tag: &'static str,
    pub accent_rgb: [u8; 3],
    pub dark_rgb: [u8; 3],
    pub light_rgb: [u8; 3],
    pub chain_spells: &'static [&'static str],
    pub fever_shout: &'static str,
    pub offset_shout: &'static str,
    pub win_quote: &'static str,
}

pub const BEKA_INFO: CharacterInfo = CharacterInfo {
    name: "BEKA-CHAN",
    model_tag: "BK-0010",
    cpu_tag: "K1801VM1",
    accent_rgb: [72, 224, 168],
    dark_rgb: [22, 68, 62],
    light_rgb: [204, 255, 232],
    chain_spells: &[
        "MOV R0,R1!",
        "K1801VM1!",
        "Q-BUS LINK!",
        "BK-0010!!",
        "ANDOS BOOST!",
        "TRAP 4!!",
        "ELORG FEVER!!",
    ],
    fever_shout: "OVERCLOCK FEVER!",
    offset_shout: "PARITY OK!",
    win_quote: "BK-0010 WINS! READY >",
};

pub const DVK_INFO: CharacterInfo = CharacterInfo {
    name: "DVK-SENPAI",
    model_tag: "DVK-3M",
    cpu_tag: "KM1801VM2",
    accent_rgb: [255, 168, 68],
    dark_rgb: [88, 36, 46],
    light_rgb: [255, 234, 194],
    chain_spells: &[
        "JMP @#177560!",
        "RAFOS!!",
        "SM-1420!",
        "DVK-3M!!",
        "RT-11 EXEC!",
        "UKNC DUAL!!",
        "PDP-11 MAX!!",
    ],
    fever_shout: "MPI BUS FEVER!",
    offset_shout: "ACK BUS!",
    win_quote: "RAFOS SUPERIORITY!",
};

impl CharacterId {
    pub const fn info(self) -> &'static CharacterInfo {
        match self {
            CharacterId::Beka => &BEKA_INFO,
            CharacterId::Dvk => &DVK_INFO,
        }
    }

    pub fn chain_spell(self, chain: u32) -> &'static str {
        let spells = self.info().chain_spells;
        let idx = (chain.saturating_sub(1) as usize).min(spells.len() - 1);
        spells[idx]
    }
}

pub struct HardwareTier {
    pub level: u32,
    pub model: &'static str,
    pub year: &'static str,
    pub cpu: &'static str,
    pub os_note: &'static str,
    pub fall_speed: f32, // cells per second
    pub five_colors: bool,
}

pub const HARDWARE_TIERS: &[HardwareTier] = &[
    HardwareTier {
        level: 1,
        model: "ELEKTRONIKA-60",
        year: "1978",
        cpu: "M2 LSI-11 CLONE",
        os_note: "TETRIS ORIGIN",
        fall_speed: 1.5,
        five_colors: false,
    },
    HardwareTier {
        level: 2,
        model: "SM-3 EVM",
        year: "1977",
        cpu: "PDP-11/05 CLASS",
        os_note: "OBSHCHAYA SHINA",
        fall_speed: 1.9,
        five_colors: false,
    },
    HardwareTier {
        level: 3,
        model: "SM-4 EVM",
        year: "1979",
        cpu: "PDP-11/34 CLASS",
        os_note: "RAFOS / FOBOS",
        fall_speed: 2.4,
        five_colors: false,
    },
    HardwareTier {
        level: 4,
        model: "BK-0010-01",
        year: "1985",
        cpu: "K1801VM1 3MHZ",
        os_note: "32KB HOME MICRO",
        fall_speed: 3.0,
        five_colors: false,
    },
    HardwareTier {
        level: 5,
        model: "DVK-2M",
        year: "1984",
        cpu: "K1801VM1 / MPI",
        os_note: "DIALOG STATION",
        fall_speed: 3.7,
        five_colors: false,
    },
    HardwareTier {
        level: 6,
        model: "DVK-3M",
        year: "1986",
        cpu: "KM1801VM2 5MHZ",
        os_note: "RT-11 / Q-BUS",
        fall_speed: 4.5,
        five_colors: true,
    },
    HardwareTier {
        level: 7,
        model: "UKNC MS-0511",
        year: "1987",
        cpu: "DUAL KM1801VM2",
        os_note: "8MHZ+6MHZ TWIN",
        fall_speed: 5.4,
        five_colors: true,
    },
    HardwareTier {
        level: 8,
        model: "BK-0011M",
        year: "1990",
        cpu: "K1801VM1 4MHZ",
        os_note: "128KB / ANDOS",
        fall_speed: 6.4,
        five_colors: true,
    },
    HardwareTier {
        level: 9,
        model: "SM-1420",
        year: "1983",
        cpu: "PDP-11/44 CLASS",
        os_note: "UNIBUS RACK",
        fall_speed: 7.5,
        five_colors: true,
    },
    HardwareTier {
        level: 10,
        model: "ELORG K1801 MAX",
        year: "1991",
        cpu: "OCTAL OVERDRIVE",
        os_note: "177560 CSR FULL",
        fall_speed: 9.0,
        five_colors: true,
    },
];

pub fn tier_for_cleared(cleared: u32) -> &'static HardwareTier {
    let idx = ((cleared / 28) as usize).min(HARDWARE_TIERS.len() - 1);
    &HARDWARE_TIERS[idx]
}
