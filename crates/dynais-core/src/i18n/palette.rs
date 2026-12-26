use std::collections::BTreeMap;

const KEYS: [&str; 11] = [
    "slash_title",
    "slash_desc",
    "slash_ask",
    "slash_confirm",
    "slash_import",
    "slash_unavailable",
    "slash_name",
    "slash_icon",
    "slash_script",
    "slash_save",
    "slash_delete",
];
#[rustfmt::skip]
const ROWS: [(&str, [&str; 11]); 40] = [
    ("tr", ["Özel / komutları", "Açıklama", "Çalıştırmadan önce sor", "Onayla", "Bu komutu içe aktar", "Kullanılamıyor", "Ad", "Simge", "Komut", "Kaydet", "Sil"]),
    ("en", ["Custom / commands", "Description", "Ask before running", "Confirm", "Import this command", "Unavailable", "Name", "Icon", "Command", "Save", "Delete"]),
    ("de", ["Eigene /-Befehle", "Beschreibung", "Vor Ausführung fragen", "Bestätigen", "Diesen Befehl importieren", "Nicht verfügbar", "Name", "Symbol", "Befehl", "Speichern", "Löschen"]),
    ("fr", ["Commandes / personnalisées", "Description", "Demander avant l’exécution", "Confirmer", "Importer cette commande", "Indisponible", "Nom", "Icône", "Commande", "Enregistrer", "Supprimer"]),
    ("es", ["Comandos / personalizados", "Descripción", "Preguntar antes de ejecutar", "Confirmar", "Importar este comando", "No disponible", "Nombre", "Icono", "Comando", "Guardar", "Eliminar"]),
    ("it", ["Comandi / personalizzati", "Descrizione", "Chiedi prima di eseguire", "Conferma", "Importa questo comando", "Non disponibile", "Nome", "Icona", "Comando", "Salva", "Elimina"]),
    ("pt", ["Comandos / personalizados", "Descrição", "Perguntar antes de executar", "Confirmar", "Importar este comando", "Indisponível", "Nome", "Ícone", "Comando", "Guardar", "Eliminar"]),
    ("ru", ["Свои команды /", "Описание", "Спрашивать перед запуском", "Подтвердить", "Импортировать эту команду", "Недоступно", "Имя", "Значок", "Команда", "Сохранить", "Удалить"]),
    ("uk", ["Власні команди /", "Опис", "Запитувати перед запуском", "Підтвердити", "Імпортувати цю команду", "Недоступно", "Назва", "Піктограма", "Команда", "Зберегти", "Видалити"]),
    ("pl", ["Własne polecenia /", "Opis", "Pytaj przed uruchomieniem", "Potwierdź", "Importuj to polecenie", "Niedostępne", "Nazwa", "Ikona", "Polecenie", "Zapisz", "Usuń"]),
    ("nl", ["Eigen /-opdrachten", "Beschrijving", "Vragen voor uitvoering", "Bevestigen", "Deze opdracht importeren", "Niet beschikbaar", "Naam", "Pictogram", "Opdracht", "Opslaan", "Verwijderen"]),
    ("sv", ["Egna /-kommandon", "Beskrivning", "Fråga före körning", "Bekräfta", "Importera kommandot", "Inte tillgängligt", "Namn", "Ikon", "Kommando", "Spara", "Ta bort"]),
    ("no", ["Egne /-kommandoer", "Beskrivelse", "Spør før kjøring", "Bekreft", "Importer denne kommandoen", "Ikke tilgjengelig", "Navn", "Ikon", "Kommando", "Lagre", "Slett"]),
    ("da", ["Egne /-kommandoer", "Beskrivelse", "Spørg før kørsel", "Bekræft", "Importér denne kommando", "Ikke tilgængelig", "Navn", "Ikon", "Kommando", "Gem", "Slet"]),
    ("fi", ["Omat /-komennot", "Kuvaus", "Kysy ennen suoritusta", "Vahvista", "Tuo tämä komento", "Ei käytettävissä", "Nimi", "Kuvake", "Komento", "Tallenna", "Poista"]),
    ("cs", ["Vlastní příkazy /", "Popis", "Zeptat se před spuštěním", "Potvrdit", "Importovat tento příkaz", "Nedostupné", "Název", "Ikona", "Příkaz", "Uložit", "Smazat"]),
    ("sk", ["Vlastné príkazy /", "Popis", "Spýtať sa pred spustením", "Potvrdiť", "Importovať tento príkaz", "Nedostupné", "Názov", "Ikona", "Príkaz", "Uložiť", "Odstrániť"]),
    ("hu", ["Egyéni / parancsok", "Leírás", "Kérdezzen rá futtatás előtt", "Megerősítés", "Parancs importálása", "Nem érhető el", "Név", "Ikon", "Parancs", "Mentés", "Törlés"]),
    ("ro", ["Comenzi / personalizate", "Descriere", "Întreabă înainte de rulare", "Confirmă", "Importă această comandă", "Indisponibil", "Nume", "Pictogramă", "Comandă", "Salvează", "Șterge"]),
    ("el", ["Προσαρμοσμένες εντολές /", "Περιγραφή", "Ερώτηση πριν από την εκτέλεση", "Επιβεβαίωση", "Εισαγωγή αυτής της εντολής", "Μη διαθέσιμο", "Όνομα", "Εικονίδιο", "Εντολή", "Αποθήκευση", "Διαγραφή"]),
    ("bg", ["Персонализирани команди /", "Описание", "Питай преди изпълнение", "Потвърди", "Импортирай тази команда", "Не е достъпно", "Име", "Икона", "Команда", "Запази", "Изтрий"]),
    ("sr", ["Lične / komande", "Opis", "Pitaj pre pokretanja", "Potvrdi", "Uvezi ovu komandu", "Nedostupno", "Naziv", "Ikona", "Komanda", "Sačuvaj", "Obriši"]),
    ("hr", ["Vlastite / naredbe", "Opis", "Pitaj prije pokretanja", "Potvrdi", "Uvezi ovu naredbu", "Nedostupno", "Naziv", "Ikona", "Naredba", "Spremi", "Izbriši"]),
    ("az", ["Fərdi / əmrləri", "Təsvir", "İşə salmazdan əvvəl soruş", "Təsdiqlə", "Bu əmri idxal et", "Əlçatan deyil", "Ad", "İkon", "Əmr", "Yadda saxla", "Sil"]),
    ("kk", ["Жеке / пәрмендері", "Сипаттама", "Іске қоспас бұрын сұрау", "Растау", "Осы пәрменді импорттау", "Қолжетімсіз", "Атау", "Белгіше", "Пәрмен", "Сақтау", "Жою"]),
    ("uz", ["Shaxsiy / buyruqlar", "Tavsif", "Ishga tushirishdan oldin soʻrash", "Tasdiqlash", "Bu buyruqni import qilish", "Mavjud emas", "Nomi", "Belgi", "Buyruq", "Saqlash", "Oʻchirish"]),
    ("ar", ["أوامر / مخصصة", "الوصف", "السؤال قبل التشغيل", "تأكيد", "استيراد هذا الأمر", "غير متاح", "الاسم", "الرمز", "الأمر", "حفظ", "حذف"]),
    ("fa", ["فرمان‌های سفارشی /", "توضیح", "پیش از اجرا سؤال شود", "تأیید", "درون‌ریزی این فرمان", "در دسترس نیست", "نام", "نماد", "فرمان", "ذخیره", "حذف"]),
    ("he", ["פקודות / מותאמות אישית", "תיאור", "בקשת אישור לפני הפעלה", "אישור", "ייבוא פקודה זו", "לא זמין", "שם", "סמל", "פקודה", "שמירה", "מחיקה"]),
    ("hi", ["कस्टम / कमांड", "विवरण", "चलाने से पहले पूछें", "पुष्टि करें", "यह कमांड आयात करें", "उपलब्ध नहीं", "नाम", "आइकन", "कमांड", "सहेजें", "हटाएँ"]),
    ("bn", ["নিজস্ব / কমান্ড", "বিবরণ", "চালানোর আগে জিজ্ঞাসা করুন", "নিশ্চিত করুন", "এই কমান্ড আমদানি করুন", "অনুপলব্ধ", "নাম", "আইকন", "কমান্ড", "সংরক্ষণ", "মুছুন"]),
    ("ur", ["حسبِ ضرورت / احکامات", "تفصیل", "چلانے سے پہلے پوچھیں", "تصدیق کریں", "یہ حکم درآمد کریں", "دستیاب نہیں", "نام", "آئیکن", "حکم", "محفوظ کریں", "حذف کریں"]),
    ("id", ["Perintah / kustom", "Deskripsi", "Tanya sebelum menjalankan", "Konfirmasi", "Impor perintah ini", "Tidak tersedia", "Nama", "Ikon", "Perintah", "Simpan", "Hapus"]),
    ("ms", ["Arahan / tersuai", "Penerangan", "Tanya sebelum menjalankan", "Sahkan", "Import arahan ini", "Tidak tersedia", "Nama", "Ikon", "Arahan", "Simpan", "Padam"]),
    ("vi", ["Lệnh / tùy chỉnh", "Mô tả", "Hỏi trước khi chạy", "Xác nhận", "Nhập lệnh này", "Không khả dụng", "Tên", "Biểu tượng", "Lệnh", "Lưu", "Xóa"]),
    ("th", ["คำสั่ง / แบบกำหนดเอง", "คำอธิบาย", "ถามก่อนเรียกใช้", "ยืนยัน", "นำเข้าคำสั่งนี้", "ไม่พร้อมใช้งาน", "ชื่อ", "ไอคอน", "คำสั่ง", "บันทึก", "ลบ"]),
    ("ko", ["사용자 지정 / 명령", "설명", "실행 전 확인", "확인", "이 명령 가져오기", "사용할 수 없음", "이름", "아이콘", "명령", "저장", "삭제"]),
    ("ja", ["カスタム / コマンド", "説明", "実行前に確認", "確認", "このコマンドをインポート", "利用不可", "名前", "アイコン", "コマンド", "保存", "削除"]),
    ("zh_CN", ["自定义 / 命令", "说明", "运行前询问", "确认", "导入此命令", "不可用", "名称", "图标", "命令", "保存", "删除"]),
    ("zh_TW", ["自訂 / 指令", "說明", "執行前詢問", "確認", "匯入此指令", "無法使用", "名稱", "圖示", "指令", "儲存", "刪除"]),
 ];

pub(super) fn insert(out: &mut BTreeMap<String, String>, code: &str) {
    let row = ROWS.iter().find(|r| r.0 == code).unwrap_or(&ROWS[1]);
    out.extend(
        KEYS.into_iter()
            .zip(row.1)
            .map(|(k, v)| (k.into(), v.into())),
    );
}

#[test]
fn complete_slash_translations() {
    for (code, _) in super::LANGUAGES {
        assert!(ROWS
            .iter()
            .any(|(key, row)| key == code && row.iter().all(|s| !s.is_empty())));
    }
}
