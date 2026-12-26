use std::collections::BTreeMap;

const KEYS: [&str; 14] = [
    "spectrum_shape",
    "shape_bars",
    "shape_mirror",
    "shape_dots",
    "shape_wave",
    "spectrum_height",
    "spectrum_width",
    "spectrum_gain",
    "peek_delay",
    "hover_search",
    "island_styles",
    "repo_hint",
    "repo_error",
    "installed_widgets",
];

#[rustfmt::skip]
const PACKS: &[(&str,[&str;14])] = &[
    ("tr", ["Şekil","Çubuklar","Simetrik","Noktalar","Dalga","Yükseklik","Kalınlık","Hassasiyet","Tam ekranda açılma gecikmesi","İmleç adanın üzerindeyken yazarak ara","Ada ve kontrol merkezi stilleri","Kök dizininde widget.json bulunan herkese açık bir depo gir.","Bağlantıyı, depoyu ve widget.json dosyasını kontrol et.","Kurulu araçlar"]),
    ("en", ["Shape","Bars","Symmetric","Dots","Wave","Height","Thickness","Sensitivity","Fullscreen hover delay","Type to search while hovering over the island","Island and control center styles","Enter a public repository with widget.json at the root.","Check the connection, repository and widget.json.","Installed widgets"]),
    ("de", ["Form","Balken","Symmetrisch","Punkte","Welle","Höhe","Dicke","Empfindlichkeit","Einblendverzögerung im Vollbild","Bei Mauszeiger über der Insel durch Tippen suchen","Stile für Insel und Kontrollzentrum","Öffentliches Repository mit widget.json im Stammverzeichnis eingeben.","Verbindung, Repository und widget.json prüfen.","Installierte Widgets"]),
    ("fr", ["Forme","Barres","Symétrique","Points","Onde","Hauteur","Épaisseur","Sensibilité","Délai de survol en plein écran","Saisir pour chercher au survol de l’île","Styles de l’île et du centre de contrôle","Saisissez un dépôt public avec widget.json à la racine.","Vérifiez la connexion, le dépôt et widget.json.","Widgets installés"]),
    ("es", ["Forma","Barras","Simétrico","Puntos","Onda","Altura","Grosor","Sensibilidad","Retardo al pasar el cursor en pantalla completa","Escribir para buscar con el cursor sobre la isla","Estilos de la isla y el centro de control","Introduce un repositorio público con widget.json en la raíz.","Comprueba la conexión, el repositorio y widget.json.","Widgets instalados"]),
    ("it", ["Forma","Barre","Simmetrica","Punti","Onda","Altezza","Spessore","Sensibilità","Ritardo a schermo intero","Digita per cercare con il puntatore sull’isola","Stili dell’isola e del centro di controllo","Inserisci un repository pubblico con widget.json nella radice.","Verifica la connessione, il repository e widget.json.","Widget installati"]),
    ("pt", ["Forma","Barras","Simétrico","Pontos","Onda","Altura","Espessura","Sensibilidade","Atraso em ecrã inteiro","Escrever para pesquisar com o cursor sobre a ilha","Estilos da ilha e do centro de controlo","Introduza um repositório público com widget.json na raiz.","Verifique a ligação, o repositório e widget.json.","Widgets instalados"]),
    ("ru", ["Форма","Полосы","Симметрия","Точки","Волна","Высота","Толщина","Чувствительность","Задержка в полноэкранном режиме","Поиск при вводе с курсором над островом","Стили острова и центра управления","Укажите публичный репозиторий с widget.json в корне.","Проверьте подключение, репозиторий и widget.json.","Установленные виджеты"]),
    ("uk", ["Форма","Смуги","Симетрія","Крапки","Хвиля","Висота","Товщина","Чутливість","Затримка на повному екрані","Пошук під час введення з курсором над островом","Стилі острова та центру керування","Вкажіть публічний репозиторій із widget.json у корені.","Перевірте з’єднання, репозиторій і widget.json.","Встановлені віджети"]),
    ("pl", ["Kształt","Słupki","Symetria","Kropki","Fala","Wysokość","Grubość","Czułość","Opóźnienie w trybie pełnoekranowym","Pisz, aby szukać po najechaniu na wyspę","Style wyspy i centrum sterowania","Podaj publiczne repozytorium z widget.json w katalogu głównym.","Sprawdź połączenie, repozytorium i widget.json.","Zainstalowane widżety"]),
    ("nl", ["Vorm","Balken","Symmetrisch","Stippen","Golf","Hoogte","Dikte","Gevoeligheid","Vertraging op volledig scherm","Typ om te zoeken met de aanwijzer op het eiland","Stijlen voor eiland en bedieningspaneel","Voer een openbare repository met widget.json in de hoofdmap in.","Controleer de verbinding, repository en widget.json.","Geïnstalleerde widgets"]),
    ("sv", ["Form","Staplar","Symmetrisk","Punkter","Våg","Höjd","Tjocklek","Känslighet","Fördröjning i helskärm","Skriv för att söka med pekaren över ön","Stilar för ön och kontrollcenter","Ange ett offentligt arkiv med widget.json i roten.","Kontrollera anslutning, arkiv och widget.json.","Installerade widgetar"]),
    ("no", ["Form","Stolper","Symmetrisk","Prikker","Bølge","Høyde","Tykkelse","Følsomhet","Forsinkelse i fullskjerm","Skriv for å søke med pekeren over øya","Stiler for øya og kontrollsenteret","Angi et offentlig kodelager med widget.json i roten.","Sjekk tilkobling, kodelager og widget.json.","Installerte widgeter"]),
    ("da", ["Form","Søjler","Symmetrisk","Prikker","Bølge","Højde","Tykkelse","Følsomhed","Forsinkelse i fuld skærm","Skriv for at søge med markøren over øen","Stile til øen og kontrolcenteret","Angiv et offentligt arkiv med widget.json i roden.","Kontrollér forbindelsen, arkivet og widget.json.","Installerede widgets"]),
    ("fi", ["Muoto","Palkit","Symmetrinen","Pisteet","Aalto","Korkeus","Paksuus","Herkkyys","Koko näytön viive","Hae kirjoittamalla, kun osoitin on saaren päällä","Saaren ja ohjauskeskuksen tyylit","Anna julkinen tietovarasto, jonka juuressa on widget.json.","Tarkista yhteys, tietovarasto ja widget.json.","Asennetut widgetit"]),
    ("cs", ["Tvar","Sloupce","Symetrický","Tečky","Vlna","Výška","Tloušťka","Citlivost","Prodleva v režimu celé obrazovky","Hledat psaním s kurzorem nad ostrovem","Styly ostrova a ovládacího centra","Zadejte veřejný repozitář s widget.json v kořenovém adresáři.","Zkontrolujte připojení, repozitář a widget.json.","Nainstalované widgety"]),
    ("sk", ["Tvar","Stĺpce","Symetrický","Bodky","Vlna","Výška","Hrúbka","Citlivosť","Oneskorenie na celej obrazovke","Hľadať písaním s kurzorom nad ostrovom","Štýly ostrova a ovládacieho centra","Zadajte verejný repozitár s widget.json v koreňovom adresári.","Skontrolujte pripojenie, repozitár a widget.json.","Nainštalované widgety"]),
    ("hu", ["Alak","Oszlopok","Szimmetrikus","Pontok","Hullám","Magasság","Vastagság","Érzékenység","Késleltetés teljes képernyőn","Keresés gépeléssel a sziget fölött","A sziget és a vezérlőközpont stílusai","Adjon meg egy nyilvános tárolót, amelynek gyökerében widget.json van.","Ellenőrizze a kapcsolatot, a tárolót és a widget.json fájlt.","Telepített modulok"]),
    ("ro", ["Formă","Bare","Simetric","Puncte","Undă","Înălțime","Grosime","Sensibilitate","Întârziere pe ecran complet","Scrie pentru a căuta cu cursorul pe insulă","Stiluri pentru insulă și centrul de control","Introdu un depozit public cu widget.json în rădăcină.","Verifică conexiunea, depozitul și widget.json.","Widgeturi instalate"]),
    ("el", ["Σχήμα","Μπάρες","Συμμετρία","Κουκκίδες","Κύμα","Ύψος","Πάχος","Ευαισθησία","Καθυστέρηση σε πλήρη οθόνη","Πληκτρολόγηση για αναζήτηση με τον δείκτη στο νησί","Στυλ νησιού και κέντρου ελέγχου","Δώστε δημόσιο αποθετήριο με widget.json στη ρίζα.","Ελέγξτε τη σύνδεση, το αποθετήριο και το widget.json.","Εγκατεστημένα γραφικά στοιχεία"]),
    ("bg", ["Форма","Ленти","Симетрия","Точки","Вълна","Височина","Дебелина","Чувствителност","Забавяне на цял екран","Търсене чрез писане с показалеца над острова","Стилове на острова и контролния център","Въведете публично хранилище с widget.json в основната папка.","Проверете връзката, хранилището и widget.json.","Инсталирани уиджети"]),
    ("sr", ["Облик","Траке","Симетрија","Тачке","Талас","Висина","Дебљина","Осетљивост","Кашњење преко целог екрана","Претражуј куцањем када је показивач на острву","Стилови острва и контролног центра","Унесите јавно складиште са widget.json у корену.","Проверите везу, складиште и widget.json.","Инсталирани виџети"]),
    ("hr", ["Oblik","Stupci","Simetrija","Točke","Val","Visina","Debljina","Osjetljivost","Odgoda na cijelom zaslonu","Pretraži tipkanjem s pokazivačem iznad otoka","Stilovi otoka i kontrolnog centra","Unesite javni repozitorij s widget.json u korijenu.","Provjerite vezu, repozitorij i widget.json.","Instalirani widgeti"]),
    ("az", ["Forma","Zolaqlar","Simmetrik","Nöqtələr","Dalğa","Hündürlük","Qalınlıq","Həssaslıq","Tam ekranda açılma gecikməsi","Kursor adanın üzərində olarkən yazaraq axtar","Ada və idarəetmə mərkəzi üslubları","Kök qovluğunda widget.json olan açıq depo daxil edin.","Bağlantını, deponu və widget.json faylını yoxlayın.","Quraşdırılmış vidcetlər"]),
    ("kk", ["Пішін","Бағандар","Симметрия","Нүктелер","Толқын","Биіктік","Қалыңдық","Сезімталдық","Толық экрандағы кідіріс","Меңзер арал үстінде болғанда теріп іздеу","Арал және басқару орталығының стильдері","Түбірінде widget.json бар ашық репозиторийді енгізіңіз.","Қосылымды, репозиторийді және widget.json файлын тексеріңіз.","Орнатылған виджеттер"]),
    ("uz", ["Shakl","Ustunlar","Simmetrik","Nuqtalar","To‘lqin","Balandlik","Qalinlik","Sezgirlik","To‘liq ekrandagi kechikish","Kursor orol ustida bo‘lganda yozib qidirish","Orol va boshqaruv markazi uslublari","Asosiy jildida widget.json bo‘lgan ochiq repozitoriyni kiriting.","Ulanish, repozitoriy va widget.json faylini tekshiring.","O‘rnatilgan vidjetlar"]),
    ("ar", ["الشكل","أعمدة","متماثل","نقاط","موجة","الارتفاع","السماكة","الحساسية","مهلة الظهور في ملء الشاشة","اكتب للبحث عند وضع المؤشر فوق الجزيرة","أنماط الجزيرة ومركز التحكم","أدخل مستودعًا عامًا يحتوي على widget.json في المجلد الجذر.","تحقق من الاتصال والمستودع وملف widget.json.","الأدوات المثبتة"]),
    ("fa", ["شکل","میله‌ها","متقارن","نقطه‌ها","موج","ارتفاع","ضخامت","حساسیت","تأخیر نمایش در تمام‌صفحه","وقتی نشانگر روی جزیره است با تایپ جستجو کنید","سبک‌های جزیره و مرکز کنترل","مخزن عمومی با فایل widget.json در ریشه را وارد کنید.","اتصال، مخزن و widget.json را بررسی کنید.","ابزارک‌های نصب‌شده"]),
    ("he", ["צורה","עמודות","סימטרי","נקודות","גל","גובה","עובי","רגישות","השהיה במסך מלא","חיפוש בהקלדה כשהסמן מעל האי","סגנונות האי ומרכז הבקרה","יש להזין מאגר ציבורי עם widget.json בתיקיית השורש.","יש לבדוק את החיבור, המאגר והקובץ widget.json.","יישומונים מותקנים"]),
    ("hi", ["आकार","पट्टियाँ","सममित","बिंदु","तरंग","ऊँचाई","मोटाई","संवेदनशीलता","पूर्ण स्क्रीन में दिखने की देरी","द्वीप पर कर्सर रखकर टाइप करते ही खोजें","द्वीप और नियंत्रण केंद्र की शैलियाँ","मूल फ़ोल्डर में widget.json वाली सार्वजनिक रिपॉज़िटरी दर्ज करें।","कनेक्शन, रिपॉज़िटरी और widget.json जाँचें।","इंस्टॉल किए गए विजेट"]),
    ("bn", ["আকৃতি","বার","প্রতিসম","বিন্দু","তরঙ্গ","উচ্চতা","পুরুত্ব","সংবেদনশীলতা","পূর্ণ পর্দায় দেখানোর বিলম্ব","দ্বীপের ওপর কার্সর রেখে টাইপ করে খুঁজুন","দ্বীপ ও নিয়ন্ত্রণ কেন্দ্রের ধরন","মূল ফোল্ডারে widget.json আছে এমন পাবলিক রিপোজিটরি লিখুন।","সংযোগ, রিপোজিটরি ও widget.json পরীক্ষা করুন।","ইনস্টল করা উইজেট"]),
    ("ur", ["شکل","ستون","متناسب","نقطے","لہر","اونچائی","موٹائی","حساسیت","پوری اسکرین میں ظاہر ہونے کی تاخیر","جزیرے پر کرسر رکھ کر ٹائپ کرتے ہی تلاش کریں","جزیرے اور کنٹرول سینٹر کے انداز","ایسی عوامی ریپوزٹری درج کریں جس کے بنیادی فولڈر میں widget.json ہو۔","کنکشن، ریپوزٹری اور widget.json چیک کریں۔","نصب شدہ ویجٹ"]),
    ("id", ["Bentuk","Batang","Simetris","Titik","Gelombang","Tinggi","Ketebalan","Sensitivitas","Jeda saat layar penuh","Ketik untuk mencari saat penunjuk di atas pulau","Gaya pulau dan pusat kontrol","Masukkan repositori publik dengan widget.json di direktori utama.","Periksa koneksi, repositori, dan widget.json.","Widget terpasang"]),
    ("ms", ["Bentuk","Bar","Simetri","Titik","Gelombang","Tinggi","Ketebalan","Kepekaan","Lengah skrin penuh","Taip untuk mencari semasa penuding di atas pulau","Gaya pulau dan pusat kawalan","Masukkan repositori awam dengan widget.json dalam direktori akar.","Semak sambungan, repositori dan widget.json.","Widget dipasang"]),
    ("vi", ["Hình dạng","Cột","Đối xứng","Chấm","Sóng","Chiều cao","Độ dày","Độ nhạy","Độ trễ khi toàn màn hình","Gõ để tìm kiếm khi trỏ chuột lên đảo","Kiểu đảo và trung tâm điều khiển","Nhập kho công khai có widget.json ở thư mục gốc.","Kiểm tra kết nối, kho và widget.json.","Tiện ích đã cài"]),
    ("th", ["รูปร่าง","แท่ง","สมมาตร","จุด","คลื่น","ความสูง","ความหนา","ความไว","เวลาหน่วงแบบเต็มหน้าจอ","พิมพ์เพื่อค้นหาเมื่อชี้ที่เกาะ","รูปแบบเกาะและศูนย์ควบคุม","ป้อนที่เก็บสาธารณะที่มี widget.json ในโฟลเดอร์ราก","ตรวจสอบการเชื่อมต่อ ที่เก็บ และ widget.json","วิดเจ็ตที่ติดตั้ง"]),
    ("ko", ["모양","막대","대칭","점","파동","높이","두께","감도","전체 화면 표시 지연","아일랜드 위에 포인터를 놓고 입력하여 검색","아일랜드 및 제어 센터 스타일","루트에 widget.json이 있는 공개 저장소를 입력하세요.","연결, 저장소 및 widget.json을 확인하세요.","설치된 위젯"]),
    ("ja", ["形状","バー","対称","ドット","波形","高さ","太さ","感度","全画面表示時の待ち時間","アイランドにポインターを置いて入力すると検索","アイランドとコントロールセンターのスタイル","ルートに widget.json がある公開リポジトリを入力してください。","接続、リポジトリ、widget.json を確認してください。","インストール済みウィジェット"]),
    ("zh_CN", ["形状","柱状","对称","点阵","波形","高度","粗细","灵敏度","全屏悬停延迟","指针悬停在灵动岛上时键入搜索","灵动岛和控制中心样式","输入根目录下有 widget.json 的公开仓库。","请检查网络连接、仓库和 widget.json。","已安装的小组件"]),
    ("zh_TW", ["形狀","長條","對稱","點陣","波形","高度","粗細","靈敏度","全螢幕停留延遲","游標停在動態島上時輸入以搜尋","動態島與控制中心樣式","輸入根目錄含有 widget.json 的公開儲存庫。","請檢查網路連線、儲存庫和 widget.json。","已安裝的小工具"]),
];

pub(super) fn insert(out: &mut BTreeMap<String, String>, code: &str) {
    let (_, values) = PACKS.iter().find(|p| p.0 == code).unwrap_or(&PACKS[1]);
    for (k, v) in KEYS.into_iter().zip(values) {
        out.insert(k.into(), (*v).into());
    }
}

#[test]
fn appearance_labels_cover_every_language() {
    for &(lang, _) in super::LANGUAGES {
        assert_eq!(
            PACKS
                .iter()
                .filter(|p| p.0 == lang && p.1.iter().all(|s| !s.is_empty()))
                .count(),
            1
        );
    }
}
