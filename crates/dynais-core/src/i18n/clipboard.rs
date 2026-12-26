use std::collections::BTreeMap;

const KEYS: [&str; 6] = [
    "clip_all",
    "clip_text",
    "clip_image",
    "clip_edit_copy",
    "shelf_folder",
    "shelf_remove",
];
#[rustfmt::skip]
const ROWS: [(&str, [&str; 6]); 40] = [
    ("tr", ["Tümü", "Metin", "Görsel", "Düzenleyip kopyala", "Klasör", "Raftan kaldır"]),
    ("en", ["All", "Text", "Images", "Edit and copy", "Folder", "Remove from shelf"]),
    ("de", ["Alle", "Text", "Bilder", "Bearbeiten und kopieren", "Ordner", "Aus Ablage entfernen"]),
    ("fr", ["Tout", "Texte", "Images", "Modifier et copier", "Dossier", "Retirer du bac"]),
    ("es", ["Todo", "Texto", "Imágenes", "Editar y copiar", "Carpeta", "Quitar de la bandeja"]),
    ("it", ["Tutto", "Testo", "Immagini", "Modifica e copia", "Cartella", "Rimuovi dal ripiano"]),
    ("pt", ["Tudo", "Texto", "Imagens", "Editar e copiar", "Pasta", "Retirar da bandeja"]),
    ("ru", ["Все", "Текст", "Изображения", "Изменить и скопировать", "Папка", "Убрать с полки"]),
    ("uk", ["Усе", "Текст", "Зображення", "Змінити й скопіювати", "Тека", "Зняти з полиці"]),
    ("pl", ["Wszystko", "Tekst", "Obrazy", "Edytuj i kopiuj", "Folder", "Usuń z półki"]),
    ("nl", ["Alles", "Tekst", "Afbeeldingen", "Bewerken en kopiëren", "Map", "Van de plank halen"]),
    ("sv", ["Alla", "Text", "Bilder", "Redigera och kopiera", "Mapp", "Ta bort från hyllan"]),
    ("no", ["Alle", "Tekst", "Bilder", "Rediger og kopier", "Mappe", "Fjern fra hyllen"]),
    ("da", ["Alle", "Tekst", "Billeder", "Rediger og kopiér", "Mappe", "Fjern fra hylden"]),
    ("fi", ["Kaikki", "Teksti", "Kuvat", "Muokkaa ja kopioi", "Kansio", "Poista hyllystä"]),
    ("cs", ["Vše", "Text", "Obrázky", "Upravit a zkopírovat", "Složka", "Odebrat z police"]),
    ("sk", ["Všetko", "Text", "Obrázky", "Upraviť a kopírovať", "Priečinok", "Odobrať z police"]),
    ("hu", ["Mind", "Szöveg", "Képek", "Szerkesztés és másolás", "Mappa", "Eltávolítás a polcról"]),
    ("ro", ["Toate", "Text", "Imagini", "Editează și copiază", "Dosar", "Elimină de pe raft"]),
    ("el", ["Όλα", "Κείμενο", "Εικόνες", "Επεξεργασία και αντιγραφή", "Φάκελος", "Αφαίρεση από το ράφι"]),
    ("bg", ["Всички", "Текст", "Снимки", "Редактирай и копирай", "Папка", "Премахни от рафта"]),
    ("sr", ["Sve", "Tekst", "Slike", "Uredi i kopiraj", "Fascikla", "Ukloni sa police"]),
    ("hr", ["Sve", "Tekst", "Slike", "Uredi i kopiraj", "Mapa", "Ukloni s police"]),
    ("az", ["Hamısı", "Mətn", "Şəkillər", "Düzəlt və köçür", "Qovluq", "Rəfdən sil"]),
    ("kk", ["Барлығы", "Мәтін", "Суреттер", "Өңдеу және көшіру", "Қалта", "Сөреден алу"]),
    ("uz", ["Barchasi", "Matn", "Rasmlar", "Tahrirlash va nusxalash", "Jild", "Javondan olish"]),
    ("ar", ["الكل", "نص", "صور", "تعديل ونسخ", "مجلد", "إزالة من الرف"]),
    ("fa", ["همه", "متن", "تصویر", "ویرایش و کپی", "پوشه", "برداشتن از قفسه"]),
    ("he", ["הכול", "טקסט", "תמונות", "עריכה והעתקה", "תיקייה", "הסרה מהמדף"]),
    ("hi", ["सभी", "पाठ", "चित्र", "बदलें और कॉपी करें", "फ़ोल्डर", "शेल्फ़ से हटाएँ"]),
    ("bn", ["সব", "লেখা", "ছবি", "সম্পাদনা ও কপি", "ফোল্ডার", "তাক থেকে সরান"]),
    ("ur", ["سب", "متن", "تصاویر", "ترمیم اور نقل کریں", "فولڈر", "شیلف سے ہٹائیں"]),
    ("id", ["Semua", "Teks", "Gambar", "Edit dan salin", "Folder", "Hapus dari rak"]),
    ("ms", ["Semua", "Teks", "Imej", "Sunting dan salin", "Folder", "Alih keluar daripada rak"]),
    ("vi", ["Tất cả", "Văn bản", "Ảnh", "Sửa và sao chép", "Thư mục", "Gỡ khỏi kệ"]),
    ("th", ["ทั้งหมด", "ข้อความ", "รูปภาพ", "แก้ไขและคัดลอก", "โฟลเดอร์", "นำออกจากชั้น"]),
    ("ko", ["모두", "텍스트", "이미지", "편집 후 복사", "폴더", "선반에서 제거"]),
    ("ja", ["すべて", "テキスト", "画像", "編集してコピー", "フォルダー", "シェルフから外す"]),
    ("zh_CN", ["全部", "文本", "图像", "编辑并复制", "文件夹", "从暂存架移除"]),
    ("zh_TW", ["全部", "文字", "圖片", "編輯並複製", "資料夾", "從暫存架移除"]),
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
fn complete_clipboard_translations() {
    for (code, _) in super::LANGUAGES {
        assert!(ROWS
            .iter()
            .any(|(key, row)| key == code && row.iter().all(|s| !s.is_empty())));
    }
}
