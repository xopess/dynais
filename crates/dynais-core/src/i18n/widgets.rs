use std::collections::BTreeMap;

const KEYS: [&str; 9] = ["widgets", "widgets_empty", "widget_secret", "widget_retry","widget_preview","widget_approve","widget_remove","widget_bearer","widget_stale"];

#[rustfmt::skip]
const PACKS: &[(&str,[&str;9])] = &[
    ("tr", ["Araçlar","Henüz araç kurulmadı","Erişim anahtarı gerekli","Yeniden denenecek","Önizle","Onayla","Kaldır","Anahtar bu sunucuya gönderilir","Güncel değil"]),
    ("en", ["Widgets","No widgets installed","Access token required","Waiting to retry","Preview","Approve","Remove","The token goes to this server","Stale"]),
    ("de", ["Widgets","Keine Widgets installiert","Zugriffstoken erforderlich","Neuer Versuch folgt","Vorschau","Zustimmen","Entfernen","Dieser Server erhält das Token","Veraltet"]),
    ("fr", ["Widgets","Aucun widget installé","Jeton d’accès requis","Nouvel essai en attente","Aperçu","Autoriser","Supprimer","Ce serveur reçoit le jeton","Périmé"]),
    ("es", ["Widgets","No hay widgets instalados","Se requiere un token de acceso","Esperando para reintentar","Vista previa","Autorizar","Eliminar","Este servidor recibirá el token","Sin actualizar"]),
    ("it", ["Widget","Nessun widget installato","Token di accesso richiesto","In attesa di riprovare","Anteprima","Autorizza","Rimuovi","Questo server riceve il token","Non aggiornato"]),
    ("pt", ["Widgets","Nenhum widget instalado","É necessário um token de acesso","A aguardar nova tentativa","Pré-visualizar","Autorizar","Remover","Este servidor recebe o token","Desatualizado"]),
    ("ru", ["Виджеты","Нет установленных виджетов","Нужен токен доступа","Ожидание повтора","Просмотр","Разрешить","Удалить","Этот сервер получит токен","Устарело"]),
    ("uk", ["Віджети","Немає встановлених віджетів","Потрібен токен доступу","Очікування повтору","Перегляд","Дозволити","Видалити","Цей сервер отримає токен","Застаріло"]),
    ("pl", ["Widżety","Brak zainstalowanych widżetów","Wymagany token dostępu","Oczekiwanie na ponowienie","Podgląd","Zezwól","Usuń","Ten serwer otrzyma token","Nieaktualne"]),
    ("nl", ["Widgets","Geen widgets geïnstalleerd","Toegangstoken vereist","Wachten op nieuwe poging","Voorbeeld","Toestaan","Verwijderen","Deze server ontvangt het token","Verouderd"]),
    ("sv", ["Widgetar","Inga widgetar installerade","Åtkomsttoken krävs","Väntar på nytt försök","Förhandsvisa","Godkänn","Ta bort","Denna server får din token","Inaktuellt"]),
    ("no", ["Widgeter","Ingen widgeter installert","Tilgangstoken kreves","Venter på nytt forsøk","Forhåndsvis","Godkjenn","Fjern","Denne serveren mottar tokenet","Utdatert"]),
    ("da", ["Widgets","Ingen widgets installeret","Adgangstoken kræves","Venter på nyt forsøg","Forhåndsvis","Godkend","Fjern","Denne server modtager tokenet","Forældet"]),
    ("fi", ["Widgetit","Ei asennettuja widgetejä","Käyttöoikeustunnus vaaditaan","Odotetaan uutta yritystä","Esikatselu","Hyväksy","Poista","Tämä palvelin saa tunnuksen","Vanhentunut"]),
    ("cs", ["Widgety","Nejsou nainstalovány žádné widgety","Je vyžadován přístupový token","Čekání na další pokus","Náhled","Povolit","Odebrat","Tento server obdrží token","Zastaralé"]),
    ("sk", ["Widgety","Žiadne nainštalované widgety","Vyžaduje sa prístupový token","Čaká sa na ďalší pokus","Náhľad","Povoliť","Odstrániť","Tento server dostane token","Zastarané"]),
    ("hu", ["Modulok","Nincs telepített modul","Hozzáférési token szükséges","Várakozás az újrapróbálkozásra","Előnézet","Engedélyezés","Eltávolítás","Ez a kiszolgáló megkapja a tokent","Elavult"]),
    ("ro", ["Widgeturi","Niciun widget instalat","Este necesar un token de acces","Se așteaptă reîncercarea","Previzualizare","Aprobă","Elimină","Acest server primește tokenul","Învechit"]),
    ("el", ["Γραφικά στοιχεία","Δεν έχουν εγκατασταθεί γραφικά στοιχεία","Απαιτείται διακριτικό πρόσβασης","Αναμονή για νέα προσπάθεια","Προεπισκόπηση","Έγκριση","Αφαίρεση","Ο διακομιστής θα λάβει το διακριτικό","Παλιό"]),
    ("bg", ["Уиджети","Няма инсталирани уиджети","Нужен е токен за достъп","Изчакване за нов опит","Преглед","Разреши","Премахни","Този сървър ще получи токена","Остаряло"]),
    ("sr", ["Виџети","Нема инсталираних виџета","Потребан је приступни токен","Чека се нови покушај","Преглед","Дозволи","Уклони","Овај сервер прима токен","Застарело"]),
    ("hr", ["Widgeti","Nema instaliranih widgeta","Potreban je pristupni token","Čekanje na novi pokušaj","Pregled","Odobri","Ukloni","Ovaj poslužitelj prima token","Zastarjelo"]),
    ("az", ["Vidcetlər","Heç bir vidcet quraşdırılmayıb","Giriş nişanı tələb olunur","Yeni cəhd gözlənilir","Önbaxış","Təsdiqlə","Sil","Giriş nişanı bu serverə göndərilir","Köhnə"]),
    ("kk", ["Виджеттер","Виджеттер орнатылмаған","Қатынас токені қажет","Қайта әрекет күтілуде","Алдын ала қарау","Растау","Жою","Токен осы серверге жіберіледі","Ескірген"]),
    ("uz", ["Vidjetlar","Vidjetlar oʻrnatilmagan","Kirish tokeni kerak","Qayta urinish kutilmoqda","Koʻrib chiqish","Tasdiqlash","Olib tashlash","Token shu serverga yuboriladi","Eskirgan"]),
    ("ar", ["الأدوات","لا توجد أدوات مثبّتة","رمز الوصول مطلوب","بانتظار إعادة المحاولة","معاينة","موافقة","إزالة","سيستلم هذا الخادم رمز الوصول","قديم"]),
    ("fa", ["ابزارک‌ها","ابزارکی نصب نشده است","توکن دسترسی لازم است","در انتظار تلاش دوباره","پیش‌نمایش","تأیید","حذف","توکن به این سرور فرستاده می‌شود","قدیمی"]),
    ("he", ["יישומונים","אין יישומונים מותקנים","נדרש אסימון גישה","בהמתנה לניסיון חוזר","תצוגה מקדימה","אישור","הסרה","השרת הזה יקבל את האסימון","לא עדכני"]),
    ("hi", ["विजेट","कोई विजेट इंस्टॉल नहीं है","ऐक्सेस टोकन चाहिए","दोबारा कोशिश का इंतज़ार है","पूर्वावलोकन","अनुमति दें","हटाएँ","टोकन इस सर्वर को भेजा जाएगा","पुराना"]),
    ("bn", ["উইজেট","কোনো উইজেট ইনস্টল করা নেই","অ্যাক্সেস টোকেন প্রয়োজন","আবার চেষ্টা করার জন্য অপেক্ষা করা হচ্ছে","পূর্বরূপ","অনুমোদন","সরান","এই সার্ভারে টোকেন পাঠানো হবে","পুরোনো"]),
    ("ur", ["ویجٹس","کوئی ویجٹ نصب نہیں ہے","رسائی کا ٹوکن درکار ہے","دوبارہ کوشش کا انتظار ہے","پیش منظر","منظور کریں","ہٹائیں","ٹوکن اس سرور کو بھیجا جائے گا","پرانا"]),
    ("id", ["Widget","Belum ada widget terpasang","Token akses diperlukan","Menunggu percobaan ulang","Pratinjau","Setujui","Hapus","Server ini menerima token","Usang"]),
    ("ms", ["Widget","Tiada widget dipasang","Token akses diperlukan","Menunggu untuk mencuba semula","Pratonton","Luluskan","Alih keluar","Pelayan ini menerima token","Lapuk"]),
    ("vi", ["Tiện ích","Chưa cài tiện ích nào","Cần mã truy cập","Đang đợi thử lại","Xem trước","Cho phép","Xóa","Máy chủ này nhận mã truy cập","Đã cũ"]),
    ("th", ["วิดเจ็ต","ยังไม่มีวิดเจ็ตที่ติดตั้ง","ต้องใช้โทเค็นการเข้าถึง","รอลองใหม่","ดูตัวอย่าง","อนุญาต","ลบ","เซิร์ฟเวอร์นี้จะได้รับโทเค็น","ล้าสมัย"]),
    ("ko", ["위젯","설치된 위젯 없음","액세스 토큰 필요","재시도 대기 중","미리 보기","승인","제거","이 서버에 토큰이 전송됩니다","오래됨"]),
    ("ja", ["ウィジェット","ウィジェットがありません","アクセストークンが必要です","再試行を待機中","プレビュー","承認","削除","このサーバーにトークンを送信します","古い情報"]),
    ("zh_CN", ["小组件","尚未安装小组件","需要访问令牌","等待重试","预览","批准","移除","此服务器将收到令牌","已过期"]),
    ("zh_TW", ["小工具","尚未安裝小工具","需要存取權杖","等待重試","預覽","核准","移除","此伺服器將收到權杖","已過期"]),
];

pub(super) fn insert(out: &mut BTreeMap<String, String>, code: &str) {
    let (_, values) = PACKS.iter().find(|p| p.0 == code).unwrap_or(&PACKS[1]);
    for (k, v) in KEYS.into_iter().zip(values) {
        out.insert(k.into(), (*v).into());
    }
}

#[test]
fn widget_labels_cover_every_language() {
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
