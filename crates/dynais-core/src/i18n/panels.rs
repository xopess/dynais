use std::collections::BTreeMap;

const KEYS: [&str; 7] = ["clip_empty", "no_matches", "wifi_empty", "display_empty", "update_island", "update_terminal", "unit_sec"];
#[rustfmt::skip]
const ROWS: [(&str, [&str; 7]); 40] = [
    ("tr", ["Pano boş", "Sonuç yok", "Ağ bulunamadı", "Ekran bulunamadı", "Adada güncelle", "Terminalde güncelle", "sn"]),
    ("en", ["Clipboard is empty", "No matches", "No networks found", "No displays found", "Update in the island", "Update in terminal", "s"]),
    ("de", ["Zwischenablage ist leer", "Keine Treffer", "Keine Netzwerke gefunden", "Keine Bildschirme gefunden", "In der Insel aktualisieren", "Im Terminal aktualisieren", "s"]),
    ("fr", ["Presse-papiers vide", "Aucun résultat", "Aucun réseau détecté", "Aucun écran détecté", "Mettre à jour dans l’îlot", "Mettre à jour dans le terminal", "s"]),
    ("es", ["Portapapeles vacío", "Sin resultados", "No se encontraron redes", "No se encontraron pantallas", "Actualizar en la isla", "Actualizar en la terminal", "s"]),
    ("it", ["Appunti vuoti", "Nessun risultato", "Nessuna rete trovata", "Nessuno schermo trovato", "Aggiorna nell’isola", "Aggiorna nel terminale", "s"]),
    ("pt", ["Área de transferência vazia", "Sem resultados", "Nenhuma rede encontrada", "Nenhum monitor encontrado", "Atualizar na ilha", "Atualizar no terminal", "s"]),
    ("ru", ["Буфер обмена пуст", "Нет совпадений", "Сети не найдены", "Экраны не найдены", "Обновить в островке", "Обновить в терминале", "с"]),
    ("uk", ["Буфер обміну порожній", "Збігів немає", "Мереж не знайдено", "Екранів не знайдено", "Оновити в острівці", "Оновити в терміналі", "с"]),
    ("pl", ["Schowek jest pusty", "Brak wyników", "Nie znaleziono sieci", "Nie znaleziono ekranów", "Aktualizuj na wyspie", "Aktualizuj w terminalu", "s"]),
    ("nl", ["Klembord is leeg", "Geen resultaten", "Geen netwerken gevonden", "Geen schermen gevonden", "Bijwerken in het eiland", "Bijwerken in terminal", "s"]),
    ("sv", ["Urklipp är tomt", "Inga träffar", "Inga nätverk hittades", "Inga skärmar hittades", "Uppdatera i ön", "Uppdatera i terminalen", "s"]),
    ("no", ["Utklippstavlen er tom", "Ingen treff", "Ingen nettverk funnet", "Ingen skjermer funnet", "Oppdater på øya", "Oppdater i terminalen", "s"]),
    ("da", ["Udklipsholderen er tom", "Ingen resultater", "Ingen netværk fundet", "Ingen skærme fundet", "Opdater på øen", "Opdater i terminalen", "s"]),
    ("fi", ["Leikepöytä on tyhjä", "Ei osumia", "Verkkoja ei löytynyt", "Näyttöjä ei löytynyt", "Päivitä saarekkeessa", "Päivitä päätteessä", "s"]),
    ("cs", ["Schránka je prázdná", "Žádné výsledky", "Nenalezeny žádné sítě", "Nenalezeny žádné displeje", "Aktualizovat na ostrůvku", "Aktualizovat v terminálu", "s"]),
    ("sk", ["Schránka je prázdna", "Žiadne výsledky", "Nenašli sa žiadne siete", "Nenašli sa žiadne obrazovky", "Aktualizovať na ostrovčeku", "Aktualizovať v termináli", "s"]),
    ("hu", ["A vágólap üres", "Nincs találat", "Nem található hálózat", "Nem található kijelző", "Frissítés a szigeten", "Frissítés terminálban", "mp"]),
    ("ro", ["Clipboard gol", "Niciun rezultat", "Nicio rețea găsită", "Niciun ecran găsit", "Actualizează în insulă", "Actualizează în terminal", "s"]),
    ("el", ["Το πρόχειρο είναι κενό", "Χωρίς αποτελέσματα", "Δεν βρέθηκαν δίκτυα", "Δεν βρέθηκαν οθόνες", "Ενημέρωση στη νησίδα", "Ενημέρωση στο τερματικό", "δ"]),
    ("bg", ["Клипбордът е празен", "Няма резултати", "Няма намерени мрежи", "Няма намерени екрани", "Обновяване в острова", "Обновяване в терминала", "с"]),
    ("sr", ["Ostava je prazna", "Nema rezultata", "Nema pronađenih mreža", "Nema pronađenih ekrana", "Ažuriraj na ostrvu", "Ažuriraj u terminalu", "s"]),
    ("hr", ["Međuspremnik je prazan", "Nema rezultata", "Nema pronađenih mreža", "Nema pronađenih zaslona", "Ažuriraj na otoku", "Ažuriraj u terminalu", "s"]),
    ("az", ["Mübadilə buferi boşdur", "Nəticə yoxdur", "Şəbəkə tapılmadı", "Ekran tapılmadı", "Adada yenilə", "Terminalda yenilə", "san"]),
    ("kk", ["Алмасу буфері бос", "Нәтиже жоқ", "Желі табылмады", "Экран табылмады", "Аралда жаңарту", "Терминалда жаңарту", "с"]),
    ("uz", ["Bufer bo‘sh", "Natija yo‘q", "Tarmoq topilmadi", "Ekran topilmadi", "Orolda yangilash", "Terminalda yangilash", "s"]),
    ("ar", ["الحافظة فارغة", "لا توجد نتائج", "لم يتم العثور على شبكات", "لم يتم العثور على شاشات", "التحديث في الجزيرة", "التحديث في الطرفية", "ث"]),
    ("fa", ["حافظهٔ موقت خالی است", "نتیجه‌ای یافت نشد", "شبکه‌ای پیدا نشد", "نمایشگری پیدا نشد", "به‌روزرسانی در جزیره", "به‌روزرسانی در پایانه", "ث"]),
    ("he", ["הלוח ריק", "אין תוצאות", "לא נמצאו רשתות", "לא נמצאו מסכים", "עדכון באי", "עדכון במסוף", "שנ׳"]),
    ("hi", ["क्लिपबोर्ड खाली है", "कोई परिणाम नहीं", "कोई नेटवर्क नहीं मिला", "कोई डिस्प्ले नहीं मिला", "आइलैंड में अपडेट करें", "टर्मिनल में अपडेट करें", "से"]),
    ("bn", ["ক্লিপবোর্ড খালি", "কোনো ফলাফল নেই", "কোনো নেটওয়ার্ক পাওয়া যায়নি", "কোনো ডিসপ্লে পাওয়া যায়নি", "আইল্যান্ডে আপডেট করুন", "টার্মিনালে আপডেট করুন", "সে"]),
    ("ur", ["کلپ بورڈ خالی ہے", "کوئی نتیجہ نہیں", "کوئی نیٹ ورک نہیں ملا", "کوئی ڈسپلے نہیں ملا", "آئی لینڈ میں اپ ڈیٹ کریں", "ٹرمینل میں اپ ڈیٹ کریں", "سیکنڈ"]),
    ("id", ["Papan klip kosong", "Tidak ada hasil", "Jaringan tidak ditemukan", "Layar tidak ditemukan", "Perbarui di pulau", "Perbarui di terminal", "dtk"]),
    ("ms", ["Papan klip kosong", "Tiada hasil", "Tiada rangkaian ditemui", "Tiada paparan ditemui", "Kemas kini di pulau", "Kemas kini di terminal", "s"]),
    ("vi", ["Bộ nhớ tạm trống", "Không có kết quả", "Không tìm thấy mạng", "Không tìm thấy màn hình", "Cập nhật trong đảo", "Cập nhật trong thiết bị đầu cuối", "giây"]),
    ("th", ["คลิปบอร์ดว่าง", "ไม่พบผลลัพธ์", "ไม่พบเครือข่าย", "ไม่พบจอแสดงผล", "อัปเดตในไอแลนด์", "อัปเดตในเทอร์มินัล", "วิ"]),
    ("ko", ["클립보드가 비어 있습니다", "결과 없음", "네트워크를 찾을 수 없음", "디스플레이를 찾을 수 없음", "아일랜드에서 업데이트", "터미널에서 업데이트", "초"]),
    ("ja", ["クリップボードは空です", "該当なし", "ネットワークが見つかりません", "ディスプレイが見つかりません", "アイランドで更新", "端末で更新", "秒"]),
    ("zh_CN", ["剪贴板为空", "无匹配结果", "未找到网络", "未找到显示器", "在岛内更新", "在终端更新", "秒"]),
    ("zh_TW", ["剪貼簿是空的", "沒有相符結果", "找不到網路", "找不到顯示器", "在島內更新", "在終端機更新", "秒"]),
 ];

pub(super) fn insert(out: &mut BTreeMap<String, String>, code: &str) {
    let row = ROWS.iter().find(|r| r.0 == code).unwrap_or(&ROWS[1]);
    out.extend(KEYS.into_iter().zip(row.1).map(|(k,v)| (k.into(), v.into())));
}

#[test]
fn complete_panel_translations() {
    for (code, _) in super::LANGUAGES {
        assert!(ROWS.iter().any(|(key,row)| key == code && row.iter().all(|s| !s.is_empty())));
    }
}
