use std::collections::BTreeMap;
#[rustfmt::skip]
const LABELS:[(&str,[&str;5]);40]=[
    ("tr",["Otomatik tema", "Oyun modu", "Döviz kurları", "Sıvı cam", "Dinamik adada göster"]),
    ("en",["Auto theme", "Game mode", "Exchange rates", "Liquid glass", "Show on Dynamic Island"]),
    ("de",["Auto-Design", "Spielmodus", "Wechselkurse", "Flüssigglas", "Auf der dynamischen Insel anzeigen"]),
    ("fr",["Thème auto", "Mode jeu", "Taux de change", "Verre liquide", "Afficher sur l’îlot dynamique"]),
    ("es",["Tema automático", "Modo juego", "Tipos de cambio", "Cristal líquido", "Mostrar en la isla dinámica"]),
    ("it",["Tema automatico", "Modalità gioco", "Tassi di cambio", "Vetro liquido", "Mostra sull’isola dinamica"]),
    ("pt",["Tema automático", "Modo jogo", "Taxas de câmbio", "Vidro líquido", "Mostrar na ilha dinâmica"]),
    ("ru",["Автотема", "Игровой режим", "Курсы валют", "Жидкое стекло", "Показывать на динамическом острове"]),
    ("uk",["Автотема", "Ігровий режим", "Курси валют", "Рідке скло", "Показувати на динамічному острові"]),
    ("pl",["Motyw auto", "Tryb gry", "Kursy walut", "Płynne szkło", "Pokaż na dynamicznej wyspie"]),
    ("nl",["Auto-thema", "Spelmodus", "Wisselkoersen", "Vloeibaar glas", "Tonen op het dynamische eiland"]),
    ("sv",["Autotema", "Spelläge", "Växelkurser", "Flytande glas", "Visa på den dynamiska ön"]),
    ("no",["Autotema", "Spillmodus", "Valutakurser", "Flytende glass", "Vis på den dynamiske øya"]),
    ("da",["Autotema", "Spiltilstand", "Valutakurser", "Flydende glas", "Vis på den dynamiske ø"]),
    ("fi",["Autoteema", "Pelitila", "Valuuttakurssit", "Nestemäinen lasi", "Näytä dynaamisessa saaressa"]),
    ("cs",["Auto motiv", "Herní režim", "Kurzy měn", "Tekuté sklo", "Zobrazit na dynamickém ostrově"]),
    ("sk",["Auto téma", "Herný režim", "Kurzy mien", "Tekuté sklo", "Zobraziť na dynamickom ostrove"]),
    ("hu",["Auto téma", "Játék mód", "Árfolyamok", "Folyékony üveg", "Megjelenítés a dinamikus szigeten"]),
    ("ro",["Temă automată", "Mod joc", "Cursuri valutare", "Sticlă lichidă", "Arată pe insula dinamică"]),
    ("el",["Αυτόματο θέμα", "Λειτουργία παιχνιδιού", "Ισοτιμίες", "Υγρό γυαλί", "Εμφάνιση στη δυναμική νησίδα"]),
    ("bg",["Авто тема", "Игрален режим", "Валутни курсове", "Течно стъкло", "Показване на динамичния остров"]),
    ("sr",["Ауто тема", "Режим игре", "Курсеви", "Течно стакло", "Прикажи на динамичком острву"]),
    ("hr",["Auto tema", "Način igre", "Tečajevi", "Tekuće staklo", "Prikaži na dinamičkom otoku"]),
    ("az",["Avtomatik mövzu", "Oyun rejimi", "Məzənnələr", "Maye şüşə", "Dinamik adada göstər"]),
    ("kk",["Авто тақырып", "Ойын режимі", "Валюта бағамы", "Сұйық шыны", "Динамикалық аралда көрсету"]),
    ("uz",["Avto mavzu", "O‘yin rejimi", "Valyuta kurslari", "Suyuq shisha", "Dinamik orolda ko‘rsatish"]),
    ("ar",["مظهر تلقائي", "وضع الألعاب", "أسعار الصرف", "زجاج سائل", "إظهار على الجزيرة الديناميكية"]),
    ("fa",["پوسته خودکار", "حالت بازی", "نرخ ارز", "شیشهٔ مایع", "نمایش در جزیرهٔ پویا"]),
    ("he",["ערכת נושא אוטומטית", "מצב משחק", "שערי מטבע", "זכוכית נוזלית", "הצגה באי הדינמי"]),
    ("hi",["स्वतः थीम", "गेम मोड", "विनिमय दरें", "तरल काँच", "डायनेमिक आइलैंड पर दिखाएँ"]),
    ("bn",["স্বয়ংক্রিয় থিম", "গেম মোড", "বিনিময় হার", "তরল কাচ", "ডায়নামিক আইল্যান্ডে দেখান"]),
    ("ur",["خودکار تھیم", "گیم موڈ", "شرح مبادلہ", "مائع شیشہ", "ڈائنامک آئی لینڈ پر دکھائیں"]),
    ("id",["Tema otomatis", "Mode gim", "Kurs", "Kaca cair", "Tampilkan di pulau dinamis"]),
    ("ms",["Tema auto", "Mod permainan", "Kadar tukaran", "Kaca cecair", "Tunjukkan pada pulau dinamik"]),
    ("vi",["Giao diện tự động", "Chế độ game", "Tỷ giá", "Kính lỏng", "Hiện trên đảo động"]),
    ("th",["ธีมอัตโนมัติ", "โหมดเกม", "อัตราแลกเปลี่ยน", "กระจกเหลว", "แสดงบนเกาะไดนามิก"]),
    ("ko",["자동 테마", "게임 모드", "환율", "액체 유리", "다이내믹 아일랜드에 표시"]),
    ("ja",["自動テーマ", "ゲームモード", "為替レート", "リキッドガラス", "ダイナミックアイランドに表示"]),
    ("zh_CN",["自动主题", "游戏模式", "汇率", "液态玻璃", "在灵动岛上显示"]),
    ("zh_TW",["自動佈景", "遊戲模式", "匯率", "液態玻璃", "在動態島上顯示"]),
];
pub(super) fn insert(out: &mut BTreeMap<String, String>, code: &str) {
    let row = LABELS.iter().find(|r| r.0 == code).unwrap_or(&LABELS[1]);
    for (key, label) in ["auto_theme", "game_mode", "rates", "liquid_glass", "weather_in_island"].into_iter().zip(row.1) {
        out.insert(key.into(), label.into());
    }
}
