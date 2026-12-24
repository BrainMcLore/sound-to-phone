#[derive(Clone, Copy, PartialEq)]
pub enum Lang {
    Ru,
    En,
    Uk,
}

impl Lang {
    pub const ALL: [(Lang, &'static str); 3] = [(Lang::Ru, "RU"), (Lang::En, "EN"), (Lang::Uk, "UK")];

    pub fn code(self) -> &'static str {
        Self::ALL[self as usize].1
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, c)| c.eq_ignore_ascii_case(code)).map(|(l, _)| *l)
    }

    /// Windows display language.
    pub fn system() -> Self {
        let id = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
        match id & 0x3ff {
            0x19 => Lang::Ru,
            0x22 => Lang::Uk,
            _ => Lang::En,
        }
    }
}

/// Texts in the order RU, EN, UK.
pub type Text = [&'static str; 3];

pub const TITLE: Text = ["Звук на телефон", "Sound to Phone", "Звук на телефон"];
pub const WIFI: Text = ["Wi-Fi", "Wi-Fi", "Wi-Fi"];
pub const USB: Text = ["USB", "USB", "USB"];
pub const BLUETOOTH: Text = ["Bluetooth", "Bluetooth", "Bluetooth"];
pub const SCAN: Text = [
    "Наведи камеру телефона на код и нажми «Слушать»",
    "Point the phone camera at the code and tap Listen",
    "Наведи камеру телефона на код і натисни «Слухати»",
];
pub const COPY: Text = ["Скопировать адрес", "Copy the address", "Скопіювати адресу"];
pub const COPIED: Text = ["Адрес скопирован", "Address copied", "Адресу скопійовано"];

pub const WIFI_STEPS: [Text; 2] = [
    [
        "Подключи компьютер к той же сети Wi-Fi, что и телефон",
        "Connect this PC to the same Wi-Fi as the phone",
        "Підключи комп’ютер до тієї ж мережі Wi-Fi, що й телефон",
    ],
    ["Код появится здесь сам", "The code will appear here by itself", "Код з’явиться тут сам"],
];
pub const USB_STEPS: [Text; 3] = [
    ["Подключи телефон кабелем", "Connect the phone with a cable", "Підключи телефон кабелем"],
    [
        "Включи на нём «USB-модем», на iPhone это «Режим модема»",
        "Turn on USB tethering on it, or Personal Hotspot on an iPhone",
        "Увімкни на ньому «USB-модем», на iPhone це «Режим модема»",
    ],
    ["Код появится здесь сам", "The code will appear here by itself", "Код з’явиться тут сам"],
];
pub const BLUETOOTH_STEPS: [Text; 3] = [
    [
        "Свяжи телефон с компьютером по Bluetooth",
        "Pair the phone with this PC over Bluetooth",
        "Створи пару телефона з комп’ютером через Bluetooth",
    ],
    [
        "Включи на телефоне «Bluetooth-модем», на iPhone это «Режим модема»",
        "Turn on Bluetooth tethering on the phone, or Personal Hotspot on an iPhone",
        "Увімкни на телефоні «Bluetooth-модем», на iPhone це «Режим модема»",
    ],
    [
        "В Windows открой телефон в списке устройств и подключись к его сети (PAN)",
        "In Windows, open the phone in the device list and join its network (PAN)",
        "У Windows відкрий телефон у списку пристроїв і підключися до його мережі (PAN)",
    ],
];
pub const OPEN_BLUETOOTH: Text = ["Открыть устройства Bluetooth", "Open Bluetooth devices", "Відкрити пристрої Bluetooth"];
/// The PC may start using the phone's mobile internet.
pub const MOBILE_DATA: Text = [
    "Компьютер может взять интернет с телефона",
    "The PC may use the phone's mobile data",
    "Комп’ютер може взяти інтернет з телефона",
];

pub const WAITING: Text = ["Жду телефон", "Waiting for the phone", "Чекаю на телефон"];
pub const PLAYING_ON: Text = ["Слушает", "Listening:", "Слухає"];
pub const NO_SOUND: Text = ["Не могу взять звук Windows", "Cannot read the Windows sound", "Не можу взяти звук Windows"];
pub const NO_SERVER: Text = ["Не могу запустить сервер", "Cannot start the server", "Не можу запустити сервер"];
pub const MUTE: Text = ["Звук только на телефоне", "Sound only on the phone", "Звук лише на телефоні"];
pub const BLOCKED: Text = ["Не открывается?", "Page won’t open?", "Не відкривається?"];
pub const ALLOW: Text = ["Разрешить в брандмауэре", "Allow in the firewall", "Дозволити в брандмауері"];
pub const TO_TRAY: Text = ["Свернуть к часам", "Minimize to tray", "Згорнути до годинника"];
pub const CLOSE: Text = ["Закрыть", "Close", "Закрити"];
pub const UPDATED: Text = ["Новая версия", "New version", "Нова версія"];
pub const RESTART: Text = ["Перезапустить", "Restart", "Перезапустити"];
