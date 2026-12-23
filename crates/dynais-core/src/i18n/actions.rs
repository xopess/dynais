use std::collections::BTreeMap;
const KEYS: [&str; 10] = [
    "new_tab",
    "new_window",
    "new_incognito",
    "open_home",
    "open_downloads",
    "open_app",
    "monitor_follow",
    "monitor_focused",
    "monitor_primary",
    "visualizer_bars",
];
#[rustfmt::skip]
const STRINGS: &[(&str,[&str;10])] = &[
    ("tr",["Yeni Sekme Aç", "Yeni Pencere Aç", "Yeni Gizli Pencere Aç", "Ev Klasörünü Aç", "İndirilenleri Aç", "{app} Aç", "Adanın gösterileceği ekran", "Odaklanan ekran", "Birincil ekran", "Görselleştirici çubukları"]),
    ("en",["Open New Tab", "Open New Window", "Open Private Window", "Open Home Folder", "Open Downloads", "Open {app}", "Island display", "Focused display", "Primary display", "Visualizer bars"]),
    ("de",["Neuer Tab", "Neues Fenster", "Neues privates Fenster", "Persönlichen Ordner öffnen", "Downloads öffnen", "{app} öffnen", "Bildschirm der Insel", "Fokussierter Bildschirm", "Hauptbildschirm", "Visualisierungsbalken"]),
    ("fr",["Nouvel onglet", "Nouvelle fenêtre", "Nouvelle fenêtre privée", "Ouvrir le dossier personnel", "Ouvrir les téléchargements", "Ouvrir {app}", "Écran de l’île", "Écran actif", "Écran principal", "Barres de visualisation"]),
    ("es",["Nueva pestaña", "Nueva ventana", "Nueva ventana privada", "Abrir carpeta personal", "Abrir descargas", "Abrir {app}", "Pantalla de la isla", "Pantalla activa", "Pantalla principal", "Barras del visualizador"]),
    ("it",["Nuova scheda", "Nuova finestra", "Nuova finestra privata", "Apri cartella personale", "Apri scaricati", "Apri {app}", "Schermo dell’isola", "Schermo attivo", "Schermo principale", "Barre del visualizzatore"]),
    ("pt",["Nova aba", "Nova janela", "Nova janela privada", "Abrir pasta pessoal", "Abrir downloads", "Abrir {app}", "Tela da ilha", "Tela ativa", "Tela principal", "Barras do visualizador"]),
    ("ru",["Новая вкладка", "Новое окно", "Приватное окно", "Открыть домашнюю папку", "Открыть загрузки", "Открыть {app}", "Экран острова", "Активный экран", "Основной экран", "Полосы визуализатора"]),
    ("uk",["Нова вкладка", "Нове вікно", "Приватне вікно", "Відкрити домашню теку", "Відкрити завантаження", "Відкрити {app}", "Екран острова", "Активний екран", "Основний екран", "Смуги візуалізатора"]),
    ("pl",["Nowa karta", "Nowe okno", "Nowe okno prywatne", "Otwórz katalog domowy", "Otwórz pobrane", "Otwórz {app}", "Ekran wyspy", "Aktywny ekran", "Ekran główny", "Słupki wizualizatora"]),
    ("nl",["Nieuw tabblad", "Nieuw venster", "Nieuw privévenster", "Persoonlijke map openen", "Downloads openen", "{app} openen", "Scherm voor het eiland", "Actief scherm", "Hoofdscherm", "Visualisatiebalken"]),
    ("sv",["Ny flik", "Nytt fönster", "Nytt privat fönster", "Öppna hemmapp", "Öppna hämtningar", "Öppna {app}", "Skärm för ön", "Aktiv skärm", "Primär skärm", "Visualiseringsstaplar"]),
    ("no",["Ny fane", "Nytt vindu", "Nytt privat vindu", "Åpne hjemmemappe", "Åpne nedlastinger", "Åpne {app}", "Skjerm for øya", "Aktiv skjerm", "Hovedskjerm", "Visualiseringsstolper"]),
    ("da",["Ny fane", "Nyt vindue", "Nyt privat vindue", "Åbn hjemmemappe", "Åbn overførsler", "Åbn {app}", "Skærm til øen", "Aktiv skærm", "Primær skærm", "Visualiseringssøjler"]),
    ("fi",["Uusi välilehti", "Uusi ikkuna", "Uusi yksityinen ikkuna", "Avaa kotikansio", "Avaa lataukset", "Avaa {app}", "Saaren näyttö", "Aktiivinen näyttö", "Päänäyttö", "Visualisoinnin palkit"]),
    ("cs",["Nová karta", "Nové okno", "Nové anonymní okno", "Otevřít domovskou složku", "Otevřít stažené soubory", "Otevřít {app}", "Obrazovka ostrova", "Aktivní obrazovka", "Hlavní obrazovka", "Sloupce vizualizace"]),
    ("sk",["Nová karta", "Nové okno", "Nové súkromné okno", "Otvoriť domovský priečinok", "Otvoriť stiahnuté súbory", "Otvoriť {app}", "Obrazovka ostrova", "Aktívna obrazovka", "Hlavná obrazovka", "Stĺpce vizualizácie"]),
    ("hu",["Új lap", "Új ablak", "Új privát ablak", "Saját mappa megnyitása", "Letöltések megnyitása", "{app} megnyitása", "A sziget kijelzője", "Aktív kijelző", "Elsődleges kijelző", "Megjelenítő oszlopai"]),
    ("ro",["Filă nouă", "Fereastră nouă", "Fereastră privată nouă", "Deschide dosarul personal", "Deschide descărcările", "Deschide {app}", "Ecranul insulei", "Ecran activ", "Ecran principal", "Barele vizualizatorului"]),
    ("el",["Νέα καρτέλα", "Νέο παράθυρο", "Νέο ιδιωτικό παράθυρο", "Άνοιγμα προσωπικού φακέλου", "Άνοιγμα λήψεων", "Άνοιγμα {app}", "Οθόνη νησίδας", "Ενεργή οθόνη", "Κύρια οθόνη", "Μπάρες οπτικοποίησης"]),
    ("bg",["Нов раздел", "Нов прозорец", "Нов поверителен прозорец", "Отваряне на домашната папка", "Отваряне на изтеглянията", "Отваряне на {app}", "Екран на острова", "Активен екран", "Основен екран", "Ленти на визуализатора"]),
    ("sr",["Нова картица", "Нови прозор", "Нови приватни прозор", "Отвори личну фасциклу", "Отвори преузимања", "Отвори {app}", "Екран острва", "Активни екран", "Главни екран", "Траке визуелизатора"]),
    ("hr",["Nova kartica", "Novi prozor", "Novi privatni prozor", "Otvori osobnu mapu", "Otvori preuzimanja", "Otvori {app}", "Zaslon otoka", "Aktivni zaslon", "Glavni zaslon", "Stupci vizualizatora"]),
    ("az",["Yeni vərəq", "Yeni pəncərə", "Yeni məxfi pəncərə", "Ev qovluğunu aç", "Endirmələri aç", "{app} aç", "Adanın ekranı", "Aktiv ekran", "Əsas ekran", "Vizualizator zolaqları"]),
    ("kk",["Жаңа бет", "Жаңа терезе", "Жаңа жеке терезе", "Үй бумасын ашу", "Жүктемелерді ашу", "{app} ашу", "Арал экраны", "Белсенді экран", "Негізгі экран", "Визуализатор жолақтары"]),
    ("uz",["Yangi varaq", "Yangi oyna", "Yangi maxfiy oyna", "Uy jildini ochish", "Yuklamalarni ochish", "{app} ochish", "Orol ekrani", "Faol ekran", "Asosiy ekran", "Vizualizator ustunlari"]),
    ("ar",["علامة تبويب جديدة", "نافذة جديدة", "نافذة خاصة جديدة", "فتح المجلد الشخصي", "فتح التنزيلات", "فتح {app}", "شاشة الجزيرة", "الشاشة النشطة", "الشاشة الرئيسية", "أعمدة المؤثر المرئي"]),
    ("fa",["زبانهٔ جدید", "پنجرهٔ جدید", "پنجرهٔ خصوصی جدید", "باز کردن پوشهٔ خانه", "باز کردن بارگیری‌ها", "باز کردن {app}", "نمایشگر جزیره", "نمایشگر فعال", "نمایشگر اصلی", "ستون‌های مصورساز"]),
    ("he",["לשונית חדשה", "חלון חדש", "חלון פרטי חדש", "פתיחת תיקיית הבית", "פתיחת ההורדות", "פתיחת {app}", "מסך האי", "המסך הפעיל", "המסך הראשי", "עמודות המחשה"]),
    ("hi",["नया टैब", "नई विंडो", "नई निजी विंडो", "होम फ़ोल्डर खोलें", "डाउनलोड खोलें", "{app} खोलें", "आइलैंड की स्क्रीन", "सक्रिय स्क्रीन", "मुख्य स्क्रीन", "विज़ुअलाइज़र बार"]),
    ("bn",["নতুন ট্যাব", "নতুন উইন্ডো", "নতুন ব্যক্তিগত উইন্ডো", "হোম ফোল্ডার খুলুন", "ডাউনলোড খুলুন", "{app} খুলুন", "আইল্যান্ডের পর্দা", "সক্রিয় পর্দা", "প্রধান পর্দা", "ভিজুয়ালাইজার বার"]),
    ("ur",["نیا ٹیب", "نئی ونڈو", "نئی نجی ونڈو", "ہوم فولڈر کھولیں", "ڈاؤن لوڈز کھولیں", "{app} کھولیں", "جزیرے کی اسکرین", "فعال اسکرین", "بنیادی اسکرین", "ویژولائزر کی سلاخیں"]),
    ("id",["Tab baru", "Jendela baru", "Jendela pribadi baru", "Buka folder beranda", "Buka unduhan", "Buka {app}", "Layar pulau", "Layar aktif", "Layar utama", "Batang visualisasi"]),
    ("ms",["Tab baharu", "Tetingkap baharu", "Tetingkap peribadi baharu", "Buka folder utama", "Buka muat turun", "Buka {app}", "Skrin pulau", "Skrin aktif", "Skrin utama", "Bar visualisasi"]),
    ("vi",["Thẻ mới", "Cửa sổ mới", "Cửa sổ riêng tư mới", "Mở thư mục cá nhân", "Mở thư mục tải xuống", "Mở {app}", "Màn hình hiển thị đảo", "Màn hình đang dùng", "Màn hình chính", "Thanh trực quan hóa"]),
    ("th",["แท็บใหม่", "หน้าต่างใหม่", "หน้าต่างส่วนตัวใหม่", "เปิดโฟลเดอร์บ้าน", "เปิดรายการดาวน์โหลด", "เปิด {app}", "หน้าจอของเกาะ", "หน้าจอที่ใช้งาน", "หน้าจอหลัก", "แถบแสดงเสียง"]),
    ("ko",["새 탭", "새 창", "새 사생활 보호 창", "홈 폴더 열기", "다운로드 열기", "{app} 열기", "아일랜드 화면", "활성 화면", "기본 화면", "시각화 막대"]),
    ("ja",["新しいタブ", "新しいウィンドウ", "新しいプライベートウィンドウ", "ホームフォルダーを開く", "ダウンロードを開く", "{app} を開く", "アイランドの表示先", "アクティブな画面", "メイン画面", "ビジュアライザーのバー数"]),
    ("zh_CN",["新建标签页", "新建窗口", "新建隐私窗口", "打开主文件夹", "打开下载文件夹", "打开 {app}", "灵动岛显示位置", "当前屏幕", "主屏幕", "可视化条数"]),
    ("zh_TW",["新增分頁", "新增視窗", "新增隱私視窗", "開啟家目錄", "開啟下載資料夾", "開啟 {app}", "動態島顯示位置", "使用中的螢幕", "主螢幕", "視覺化長條數"]),
];
pub(super) fn insert(out: &mut BTreeMap<String, String>, code: &str) {
    let (_, values) = STRINGS
        .iter()
        .find(|entry| entry.0 == code)
        .unwrap_or(&STRINGS[1]);
    for (k, v) in KEYS.into_iter().zip(values) {
        out.insert(k.into(), (*v).into());
    }
}
#[test]
fn actions_have_one_translation_per_supported_language() {
    for &(lang, _) in super::LANGUAGES {
        let matching: Vec<_> = STRINGS.iter().filter(|row| row.0 == lang).collect();
        assert_eq!(matching.len(), 1);
        let values = matching[0].1;
        assert!(values.iter().all(|v| !v.is_empty()));
        assert_eq!(values[5].matches("{app}").count(), 1);
    }
}
