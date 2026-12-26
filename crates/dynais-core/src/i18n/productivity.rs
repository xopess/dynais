use std::collections::BTreeMap;
const KEYS: [&str; 18] = [
    "clip",
    "keep",
    "disk",
    "pin",
    "unpin",
    "clear",
    "copy",
    "search",
    "shelf",
    "drop",
    "drag",
    "choose",
    "disconnect",
    "exit",
    "ring",
    "call",
    "unavailable",
    "paste",
];
#[rustfmt::skip]
const PACKS:&[(&str,[&str;18])]=&[
    ("tr",["Pano","Geçmişi tut","Diske kaydet","Sabitle","Sabitlemeyi kaldır","Temizle","Kopyala","Ara","Dosya rafı","Dosyaları bırak","Tümünü sürükle","Seç","Bağlantıyı kes","Çıkış düğümü","Telefonumu bul","Gelen arama","Kullanılamıyor","Yapıştır"]),
    ("en",["Clipboard","Keep history","Save to disk","Pin","Unpin","Clear","Copy","Search","File shelf","Drop files","Drag all","Select","Disconnect","Exit node","Find my phone","Incoming call","Unavailable","Paste"]),
    ("de",["Zwischenablage","Verlauf speichern","Auf Datenträger speichern","Anheften","Lösen","Leeren","Kopieren","Suchen","Dateiablage","Dateien ablegen","Alle ziehen","Auswählen","Trennen","Exit-Node","Telefon finden","Eingehender Anruf","Nicht verfügbar","Einfügen"]),
    ("fr",["Presse-papiers","Conserver l’historique","Enregistrer sur disque","Épingler","Détacher","Effacer","Copier","Rechercher","Étagère de fichiers","Déposer les fichiers","Tout glisser","Choisir","Déconnecter","Nœud de sortie","Trouver mon téléphone","Appel entrant","Indisponible","Coller"]),
    ("es",["Portapapeles","Guardar historial","Guardar en disco","Fijar","Desfijar","Borrar","Copiar","Buscar","Bandeja de archivos","Suelta archivos","Arrastrar todo","Elegir","Desconectar","Nodo de salida","Buscar mi teléfono","Llamada entrante","No disponible","Pegar"]),
    ("it",["Appunti","Conserva cronologia","Salva su disco","Fissa","Sblocca","Cancella","Copia","Cerca","Vassoio file","Rilascia i file","Trascina tutto","Scegli","Disconnetti","Nodo di uscita","Trova telefono","Chiamata in arrivo","Non disponibile","Incolla"]),
    ("pt",["Área de transferência","Guardar histórico","Guardar no disco","Fixar","Desafixar","Limpar","Copiar","Procurar","Bandeja de ficheiros","Largar ficheiros","Arrastar tudo","Escolher","Desligar","Nó de saída","Encontrar telefone","Chamada recebida","Indisponível","Colar"]),
    ("ru",["Буфер обмена","Хранить историю","Сохранять на диск","Закрепить","Открепить","Очистить","Копировать","Поиск","Полка файлов","Перетащите файлы","Перетащить всё","Выбрать","Отключить","Выходной узел","Найти телефон","Входящий вызов","Недоступно","Вставить"]),
    ("uk",["Буфер обміну","Зберігати історію","Зберігати на диску","Закріпити","Відкріпити","Очистити","Копіювати","Пошук","Полиця файлів","Перетягніть файли","Перетягнути все","Вибрати","Від’єднати","Вихідний вузол","Знайти телефон","Вхідний виклик","Недоступно","Вставити"]),
    ("pl",["Schowek","Zachowaj historię","Zapisuj na dysku","Przypnij","Odepnij","Wyczyść","Kopiuj","Szukaj","Półka plików","Upuść pliki","Przeciągnij wszystko","Wybierz","Rozłącz","Węzeł wyjściowy","Znajdź telefon","Połączenie przychodzące","Niedostępne","Wklej"]),
    ("nl",["Klembord","Geschiedenis bewaren","Op schijf opslaan","Vastmaken","Losmaken","Wissen","Kopiëren","Zoeken","Bestandsplank","Bestanden neerzetten","Alles slepen","Kiezen","Verbinding verbreken","Uitgangsknooppunt","Telefoon zoeken","Inkomend gesprek","Niet beschikbaar","Plakken"]),
    ("sv",["Urklipp","Spara historik","Spara på disk","Fäst","Lossa","Rensa","Kopiera","Sök","Filhylla","Släpp filer","Dra alla","Välj","Koppla från","Utgångsnod","Hitta telefonen","Inkommande samtal","Ej tillgänglig","Klistra in"]),
    ("no",["Utklippstavle","Behold historikk","Lagre på disk","Fest","Løsne","Tøm","Kopier","Søk","Filhylle","Slipp filer","Dra alle","Velg","Koble fra","Utgangsnode","Finn telefonen","Innkommende anrop","Utilgjengelig","Lim inn"]),
    ("da",["Udklipsholder","Gem historik","Gem på disk","Fastgør","Frigør","Ryd","Kopiér","Søg","Filhylde","Slip filer","Træk alle","Vælg","Afbryd","Udgangsnode","Find telefon","Indgående opkald","Ikke tilgængelig","Indsæt"]),
    ("fi",["Leikepöytä","Säilytä historia","Tallenna levylle","Kiinnitä","Irrota","Tyhjennä","Kopioi","Hae","Tiedostohylly","Pudota tiedostot","Vedä kaikki","Valitse","Katkaise","Poistumissolmu","Etsi puhelin","Saapuva puhelu","Ei käytettävissä","Liitä"]),
    ("cs",["Schránka","Ukládat historii","Uložit na disk","Připnout","Odepnout","Vymazat","Kopírovat","Hledat","Police souborů","Přetáhněte soubory","Přetáhnout vše","Vybrat","Odpojit","Výstupní uzel","Najít telefon","Příchozí hovor","Nedostupné","Vložit"]),
    ("sk",["Schránka","Uchovať históriu","Uložiť na disk","Pripnúť","Odopnúť","Vymazať","Kopírovať","Hľadať","Polica súborov","Presuňte súbory","Presunúť všetko","Vybrať","Odpojiť","Výstupný uzol","Nájsť telefón","Prichádzajúci hovor","Nedostupné","Prilepiť"]),
    ("hu",["Vágólap","Előzmények megőrzése","Mentés lemezre","Rögzítés","Feloldás","Törlés","Másolás","Keresés","Fájlpolc","Dobja ide a fájlokat","Összes húzása","Kiválasztás","Bontás","Kilépési csomópont","Telefon keresése","Bejövő hívás","Nem érhető el","Beillesztés"]),
    ("ro",["Clipboard","Păstrează istoricul","Salvează pe disc","Fixează","Desprinde","Șterge","Copiază","Caută","Raft de fișiere","Plasează fișiere","Trage tot","Alege","Deconectează","Nod de ieșire","Găsește telefonul","Apel primit","Indisponibil","Lipește"]),
    ("el",["Πρόχειρο","Διατήρηση ιστορικού","Αποθήκευση στον δίσκο","Καρφίτσωμα","Ξεκαρφίτσωμα","Εκκαθάριση","Αντιγραφή","Αναζήτηση","Ράφι αρχείων","Αφήστε αρχεία","Σύρετε όλα","Επιλογή","Αποσύνδεση","Κόμβος εξόδου","Εύρεση τηλεφώνου","Εισερχόμενη κλήση","Μη διαθέσιμο","Επικόλληση"]),
    ("bg",["Буфер","Пази историята","Запис на диск","Закачи","Откачи","Изчисти","Копирай","Търсене","Рафт за файлове","Пуснете файлове","Плъзни всички","Избери","Прекъсни","Изходен възел","Намери телефона","Входящо обаждане","Недостъпно","Постави"]),
    ("sr",["Остава","Чувај историју","Сачувај на диск","Закачи","Откачи","Очисти","Копирај","Претражи","Полица датотека","Испусти датотеке","Превуци све","Изабери","Прекини","Излазни чвор","Пронађи телефон","Долазни позив","Недоступно","Налепи"]),
    ("hr",["Međuspremnik","Čuvaj povijest","Spremi na disk","Prikvači","Otkvači","Očisti","Kopiraj","Traži","Polica datoteka","Ispusti datoteke","Povuci sve","Odaberi","Odspoji","Izlazni čvor","Pronađi telefon","Dolazni poziv","Nedostupno","Zalijepi"]),
    ("az",["Mübadilə buferi","Tarixçəni saxla","Diskdə saxla","Bərkit","Ayır","Təmizlə","Kopyala","Axtar","Fayl rəfi","Faylları burax","Hamısını sürüklə","Seç","Əlaqəni kəs","Çıxış qovşağı","Telefonumu tap","Gələn zəng","Əlçatan deyil","Yapışdır"]),
    ("kk",["Алмасу буфері","Тарихты сақтау","Дискіге сақтау","Бекіту","Босату","Тазарту","Көшіру","Іздеу","Файл сөресі","Файлдарды тастаңыз","Барлығын сүйреу","Таңдау","Ажырату","Шығыс түйіні","Телефонды табу","Кіріс қоңырауы","Қолжетімсіз","Қою"]),
    ("uz",["Almashuv buferi","Tarixni saqlash","Diskka saqlash","Mahkamlash","Ajratish","Tozalash","Nusxalash","Qidirish","Fayllar javoni","Fayllarni tashlang","Hammasini torting","Tanlash","Uzish","Chiqish tuguni","Telefonni topish","Kiruvchi qo‘ng‘iroq","Mavjud emas","Joylash"]),
    ("ar",["الحافظة","الاحتفاظ بالسجل","حفظ على القرص","تثبيت","إلغاء التثبيت","مسح","نسخ","بحث","رف الملفات","أفلت الملفات","اسحب الكل","اختيار","قطع الاتصال","عقدة الخروج","العثور على هاتفي","مكالمة واردة","غير متاح","لصق"]),
    ("fa",["حافظه موقت","نگه‌داشتن تاریخچه","ذخیره روی دیسک","سنجاق","برداشتن سنجاق","پاک کردن","کپی","جستجو","قفسه پرونده‌ها","پرونده‌ها را رها کنید","کشیدن همه","انتخاب","قطع اتصال","گره خروجی","یافتن تلفن","تماس ورودی","در دسترس نیست","چسباندن"]),
    ("he",["לוח","שמירת היסטוריה","שמירה בדיסק","הצמדה","ביטול הצמדה","ניקוי","העתקה","חיפוש","מדף קבצים","שחרור קבצים","גרירת הכול","בחירה","ניתוק","צומת יציאה","איתור הטלפון","שיחה נכנסת","לא זמין","הדבקה"]),
    ("hi",["क्लिपबोर्ड","इतिहास रखें","डिस्क पर सहेजें","पिन करें","पिन हटाएँ","साफ़ करें","कॉपी","खोजें","फ़ाइल शेल्फ़","फ़ाइलें छोड़ें","सभी खींचें","चुनें","डिस्कनेक्ट करें","निकास नोड","फ़ोन खोजें","इनकमिंग कॉल","उपलब्ध नहीं","चिपकाएँ"]),
    ("bn",["ক্লিপবোর্ড","ইতিহাস রাখুন","ডিস্কে সংরক্ষণ","পিন করুন","পিন খুলুন","মুছুন","কপি","খুঁজুন","ফাইল তাক","ফাইল ছাড়ুন","সব টানুন","বাছুন","সংযোগ বিচ্ছিন্ন","প্রস্থান নোড","ফোন খুঁজুন","আগত কল","অনুপলব্ধ","পেস্ট"]),
    ("ur",["کلپ بورڈ","تاریخچہ رکھیں","ڈسک پر محفوظ کریں","پن کریں","پن ہٹائیں","صاف کریں","نقل","تلاش","فائل شیلف","فائلیں چھوڑیں","سب گھسیٹیں","منتخب کریں","منقطع کریں","خروج نوڈ","فون تلاش کریں","آنے والی کال","دستیاب نہیں","چسپاں کریں"]),
    ("id",["Papan klip","Simpan riwayat","Simpan ke disk","Sematkan","Lepas","Bersihkan","Salin","Cari","Rak berkas","Letakkan berkas","Seret semua","Pilih","Putuskan","Simpul keluar","Cari ponsel","Panggilan masuk","Tidak tersedia","Tempel"]),
    ("ms",["Papan klip","Simpan sejarah","Simpan ke cakera","Semat","Nyahsemat","Kosongkan","Salin","Cari","Rak fail","Lepaskan fail","Seret semua","Pilih","Putuskan","Nod keluar","Cari telefon","Panggilan masuk","Tidak tersedia","Tampal"]),
    ("vi",["Bảng nhớ tạm","Giữ lịch sử","Lưu trên đĩa","Ghim","Bỏ ghim","Xóa","Sao chép","Tìm kiếm","Kệ tệp","Thả tệp","Kéo tất cả","Chọn","Ngắt kết nối","Nút thoát","Tìm điện thoại","Cuộc gọi đến","Không khả dụng","Dán"]),
    ("th",["คลิปบอร์ด","เก็บประวัติ","บันทึกลงดิสก์","ปักหมุด","เลิกปักหมุด","ล้าง","คัดลอก","ค้นหา","ชั้นวางไฟล์","วางไฟล์","ลากทั้งหมด","เลือก","ตัดการเชื่อมต่อ","โหนดทางออก","ค้นหาโทรศัพท์","สายเรียกเข้า","ไม่พร้อมใช้งาน","วาง"]),
    ("ko",["클립보드","기록 유지","디스크에 저장","고정","고정 해제","지우기","복사","검색","파일 선반","파일 놓기","모두 끌기","선택","연결 끊기","출구 노드","휴대폰 찾기","수신 전화","사용할 수 없음","붙여넣기"]),
    ("ja",["クリップボード","履歴を保持","ディスクに保存","固定","固定解除","消去","コピー","検索","ファイル棚","ファイルをドロップ","すべてドラッグ","選択","切断","出口ノード","スマートフォンを探す","着信","利用不可","貼り付け"]),
    ("zh_CN",["剪贴板","保留历史记录","保存到磁盘","固定","取消固定","清空","复制","搜索","文件架","放下文件","拖动全部","选择","断开","出口节点","查找手机","来电","不可用","粘贴"]),
    ("zh_TW",["剪貼簿","保留歷史記錄","儲存至磁碟","釘選","取消釘選","清除","複製","搜尋","檔案架","放下檔案","拖曳全部","選擇","中斷連線","出口節點","尋找手機","來電","無法使用","貼上"]),
];
pub(super) fn insert(out: &mut BTreeMap<String, String>, code: &str) {
    let (_, values) = PACKS.iter().find(|p| p.0 == code).unwrap_or(&PACKS[1]);
    for (key, value) in KEYS.into_iter().zip(values) {
        out.insert(format!("desk_{key}"), (*value).into());
    }
    for (key, value) in [
        ("vpn", "VPN"),
        ("wireguard", "WireGuard"),
        ("tailscale", "Tailscale"),
        ("kdeconnect", "KDE Connect"),
        ("gsconnect", "GSConnect"),
        ("sms", "SMS"),
    ] {
        out.insert(format!("desk_{key}"), value.into());
    }
}
#[test]
fn productivity_labels_cover_all_locales() {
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
