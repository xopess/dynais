use std::collections::BTreeMap;
#[rustfmt::skip]
const KEYS:[&str;16]=["tools", "notes", "shot", "picker", "mixer", "weather", "battery", "focus", "meeting", "study", "night", "sleep", "region", "window", "fullscreen", "sound_fx"];
#[rustfmt::skip]
const ROWS:[(&str,[&str;16]);40]=[
    ("tr",["Araçlar", "Hızlı notlar", "Ekran yakalama", "Renk seçici", "Uygulama sesleri", "Hava durumu", "Pil sağlığı", "Odak", "Toplantı", "Çalışma", "Gece", "Müzik ve uyku", "Bölge", "Pencere", "Tam ekran", "Ses efektleri"]),
    ("en",["Tools", "Quick notes", "Screen capture", "Colour picker", "App volume", "Weather", "Battery health", "Focus", "Meeting", "Study", "Night", "Music and sleep", "Region", "Window", "Full screen", "Sound effects"]),
    ("de",["Werkzeuge", "Notizen", "Bildschirmaufnahme", "Farbwähler", "App-Lautstärke", "Wetter", "Akkuzustand", "Fokus", "Besprechung", "Lernen", "Nacht", "Musik und Schlaf", "Bereich", "Fenster", "Vollbild", "Klangeffekte"]),
    ("fr",["Outils", "Notes rapides", "Capture d’écran", "Pipette", "Volume par appli", "Météo", "État de la batterie", "Concentration", "Réunion", "Étude", "Nuit", "Musique et sommeil", "Zone", "Fenêtre", "Plein écran", "Effets sonores"]),
    ("es",["Herramientas", "Notas rápidas", "Captura de pantalla", "Selector de color", "Volumen por app", "Tiempo", "Salud de la batería", "Concentración", "Reunión", "Estudio", "Noche", "Música y sueño", "Área", "Ventana", "Pantalla completa", "Efectos de sonido"]),
    ("it",["Strumenti", "Note rapide", "Cattura schermo", "Selettore colore", "Volume per app", "Meteo", "Stato batteria", "Concentrazione", "Riunione", "Studio", "Notte", "Musica e sonno", "Area", "Finestra", "Schermo intero", "Effetti sonori"]),
    ("pt",["Ferramentas", "Notas rápidas", "Captura de tela", "Seletor de cor", "Volume por app", "Tempo", "Saúde da bateria", "Foco", "Reunião", "Estudo", "Noite", "Música e sono", "Área", "Janela", "Tela cheia", "Efeitos sonoros"]),
    ("ru",["Инструменты", "Заметки", "Захват экрана", "Пипетка", "Громкость приложений", "Погода", "Состояние батареи", "Фокус", "Встреча", "Учёба", "Ночь", "Музыка и сон", "Область", "Окно", "Весь экран", "Звуковые эффекты"]),
    ("uk",["Інструменти", "Нотатки", "Захоплення екрана", "Піпетка", "Гучність програм", "Погода", "Стан батареї", "Фокус", "Зустріч", "Навчання", "Ніч", "Музика та сон", "Область", "Вікно", "Весь екран", "Звукові ефекти"]),
    ("pl",["Narzędzia", "Notatki", "Zrzut ekranu", "Próbnik koloru", "Głośność aplikacji", "Pogoda", "Kondycja baterii", "Skupienie", "Spotkanie", "Nauka", "Noc", "Muzyka i sen", "Obszar", "Okno", "Pełny ekran", "Efekty dźwiękowe"]),
    ("nl",["Gereedschap", "Notities", "Schermopname", "Pipet", "App-volume", "Weer", "Batterijconditie", "Focus", "Vergadering", "Studie", "Nacht", "Muziek en slaap", "Gebied", "Venster", "Volledig scherm", "Geluidseffecten"]),
    ("sv",["Verktyg", "Anteckningar", "Skärminspelning", "Färgväljare", "Appvolym", "Väder", "Batterihälsa", "Fokus", "Möte", "Studier", "Natt", "Musik och sömn", "Område", "Fönster", "Helskärm", "Ljudeffekter"]),
    ("no",["Verktøy", "Notater", "Skjermopptak", "Fargevelger", "Appvolum", "Vær", "Batterihelse", "Fokus", "Møte", "Studier", "Natt", "Musikk og søvn", "Område", "Vindu", "Fullskjerm", "Lydeffekter"]),
    ("da",["Værktøjer", "Noter", "Skærmoptagelse", "Farvevælger", "Applydstyrke", "Vejr", "Batteritilstand", "Fokus", "Møde", "Studie", "Nat", "Musik og søvn", "Område", "Vindue", "Fuld skærm", "Lydeffekter"]),
    ("fi",["Työkalut", "Muistiinpanot", "Näytön kaappaus", "Värivalitsin", "Sovellusäänet", "Sää", "Akun kunto", "Keskittyminen", "Kokous", "Opiskelu", "Yö", "Musiikki ja uni", "Alue", "Ikkuna", "Koko näyttö", "Äänitehosteet"]),
    ("cs",["Nástroje", "Poznámky", "Záznam obrazovky", "Kapátko", "Hlasitost aplikací", "Počasí", "Stav baterie", "Soustředění", "Schůzka", "Studium", "Noc", "Hudba a spánek", "Oblast", "Okno", "Celá obrazovka", "Zvukové efekty"]),
    ("sk",["Nástroje", "Poznámky", "Záznam obrazovky", "Kvapkadlo", "Hlasitosť aplikácií", "Počasie", "Stav batérie", "Sústredenie", "Stretnutie", "Štúdium", "Noc", "Hudba a spánok", "Oblasť", "Okno", "Celá obrazovka", "Zvukové efekty"]),
    ("hu",["Eszközök", "Jegyzetek", "Képernyőfelvétel", "Színválasztó", "Alkalmazáshangerő", "Időjárás", "Akkumulátor állapota", "Fókusz", "Értekezlet", "Tanulás", "Éjszaka", "Zene és alvás", "Terület", "Ablak", "Teljes képernyő", "Hangeffektusok"]),
    ("ro",["Instrumente", "Notițe", "Captură ecran", "Selector culori", "Volum aplicații", "Vreme", "Stare baterie", "Concentrare", "Ședință", "Studiu", "Noapte", "Muzică și somn", "Zonă", "Fereastră", "Ecran complet", "Efecte sonore"]),
    ("el",["Εργαλεία", "Σημειώσεις", "Λήψη οθόνης", "Επιλογή χρώματος", "Ήχος εφαρμογών", "Καιρός", "Υγεία μπαταρίας", "Εστίαση", "Συνάντηση", "Μελέτη", "Νύχτα", "Μουσική και ύπνος", "Περιοχή", "Παράθυρο", "Πλήρης οθόνη", "Ηχητικά εφέ"]),
    ("bg",["Инструменти", "Бележки", "Запис на екрана", "Пипетка", "Звук на приложения", "Време", "Здраве на батерията", "Фокус", "Среща", "Учене", "Нощ", "Музика и сън", "Област", "Прозорец", "Цял екран", "Звукови ефекти"]),
    ("sr",["Алати", "Белешке", "Снимање екрана", "Избор боје", "Звук апликација", "Време", "Стање батерије", "Фокус", "Састанак", "Учење", "Ноћ", "Музика и сан", "Област", "Прозор", "Цео екран", "Звучни ефекти"]),
    ("hr",["Alati", "Bilješke", "Snimanje zaslona", "Odabir boje", "Glasnoća aplikacija", "Vrijeme", "Stanje baterije", "Fokus", "Sastanak", "Učenje", "Noć", "Glazba i san", "Područje", "Prozor", "Cijeli zaslon", "Zvučni efekti"]),
    ("az",["Alətlər", "Qeydlər", "Ekran çəkilişi", "Rəng seçici", "Tətbiq səsləri", "Hava", "Batareya sağlamlığı", "Fokus", "Görüş", "Təhsil", "Gecə", "Musiqi və yuxu", "Sahə", "Pəncərə", "Tam ekran", "Səs effektləri"]),
    ("kk",["Құралдар", "Жазбалар", "Экранды түсіру", "Түс таңдау", "Қолданба дыбысы", "Ауа райы", "Батарея күйі", "Зейін", "Кездесу", "Оқу", "Түн", "Музыка және ұйқы", "Аймақ", "Терезе", "Толық экран", "Дыбыс әсерлері"]),
    ("uz",["Asboblar", "Qaydlar", "Ekran tasviri", "Rang tanlash", "Ilova ovozi", "Ob-havo", "Batareya holati", "Diqqat", "Uchrashuv", "O‘qish", "Tun", "Musiqa va uyqu", "Soha", "Oyna", "To‘liq ekran", "Ovoz effektlari"]),
    ("ar",["الأدوات", "ملاحظات سريعة", "التقاط الشاشة", "منتقي الألوان", "صوت التطبيقات", "الطقس", "صحة البطارية", "التركيز", "اجتماع", "دراسة", "ليل", "الموسيقى والنوم", "منطقة", "نافذة", "ملء الشاشة", "المؤثرات الصوتية"]),
    ("fa",["ابزارها", "یادداشت‌ها", "ضبط صفحه", "انتخاب رنگ", "صدای برنامه‌ها", "هوا", "سلامت باتری", "تمرکز", "جلسه", "مطالعه", "شب", "موسیقی و خواب", "ناحیه", "پنجره", "تمام صفحه", "جلوه‌های صوتی"]),
    ("he",["כלים", "פתקים", "לכידת מסך", "בחירת צבע", "עוצמה ליישום", "מזג אוויר", "בריאות הסוללה", "מיקוד", "פגישה", "לימוד", "לילה", "מוזיקה ושינה", "אזור", "חלון", "מסך מלא", "אפקטים קוליים"]),
    ("hi",["औज़ार", "नोट्स", "स्क्रीन कैप्चर", "रंग चुनें", "ऐप की आवाज़", "मौसम", "बैटरी की सेहत", "फ़ोकस", "बैठक", "पढ़ाई", "रात", "संगीत और नींद", "क्षेत्र", "विंडो", "पूरी स्क्रीन", "ध्वनि प्रभाव"]),
    ("bn",["সরঞ্জাম", "নোট", "স্ক্রিন ক্যাপচার", "রং বাছাই", "অ্যাপের শব্দ", "আবহাওয়া", "ব্যাটারির স্বাস্থ্য", "মনোযোগ", "সভা", "পড়াশোনা", "রাত", "গান ও ঘুম", "অঞ্চল", "উইন্ডো", "পূর্ণ পর্দা", "শব্দের প্রভাব"]),
    ("ur",["اوزار", "نوٹس", "اسکرین کیپچر", "رنگ چنیں", "ایپ کی آواز", "موسم", "بیٹری کی صحت", "توجہ", "اجلاس", "مطالعہ", "رات", "موسیقی اور نیند", "حصہ", "ونڈو", "پوری اسکرین", "صوتی اثرات"]),
    ("id",["Alat", "Catatan", "Tangkap layar", "Pemilih warna", "Volume aplikasi", "Cuaca", "Kesehatan baterai", "Fokus", "Rapat", "Belajar", "Malam", "Musik dan tidur", "Area", "Jendela", "Layar penuh", "Efek suara"]),
    ("ms",["Alatan", "Nota", "Tangkap skrin", "Pemilih warna", "Kelantangan aplikasi", "Cuaca", "Kesihatan bateri", "Fokus", "Mesyuarat", "Belajar", "Malam", "Muzik dan tidur", "Kawasan", "Tetingkap", "Skrin penuh", "Kesan bunyi"]),
    ("vi",["Công cụ", "Ghi chú", "Chụp màn hình", "Chọn màu", "Âm lượng ứng dụng", "Thời tiết", "Sức khỏe pin", "Tập trung", "Họp", "Học tập", "Đêm", "Nhạc và ngủ", "Vùng", "Cửa sổ", "Toàn màn hình", "Hiệu ứng âm thanh"]),
    ("th",["เครื่องมือ", "บันทึกย่อ", "จับภาพหน้าจอ", "เลือกสี", "เสียงแอป", "อากาศ", "สุขภาพแบตเตอรี่", "สมาธิ", "ประชุม", "เรียน", "กลางคืน", "เพลงและการนอน", "พื้นที่", "หน้าต่าง", "เต็มจอ", "เอฟเฟกต์เสียง"]),
    ("ko",["도구", "메모", "화면 캡처", "색상 선택", "앱 볼륨", "날씨", "배터리 상태", "집중", "회의", "공부", "야간", "음악 및 수면", "영역", "창", "전체 화면", "효과음"]),
    ("ja",["ツール", "メモ", "画面キャプチャ", "色の選択", "アプリの音量", "天気", "バッテリーの状態", "集中", "会議", "勉強", "夜間", "音楽と睡眠", "範囲", "ウィンドウ", "全画面", "効果音"]),
    ("zh_CN",["工具", "便签", "屏幕捕获", "取色器", "应用音量", "天气", "电池健康", "专注", "会议", "学习", "夜间", "音乐和睡眠", "区域", "窗口", "全屏", "音效"]),
    ("zh_TW",["工具", "快速筆記", "螢幕擷取", "選色器", "應用程式音量", "天氣", "電池健康度", "專注", "會議", "學習", "夜間", "音樂與睡眠", "區域", "視窗", "全螢幕", "音效"]),
];
pub(super) fn insert(out: &mut BTreeMap<String, String>, code: &str) {
    let row = ROWS.iter().find(|r| r.0 == code).unwrap_or(&ROWS[1]);
    out.extend(
        KEYS.into_iter()
            .zip(row.1)
            .map(|(k, v)| (k.into(), v.into())),
    );
    out.insert("qr".into(), "QR".into());
}
