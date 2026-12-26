//! Keep the extra action labels out of the settings and CLI binaries.
//! The engine shares one Arc until the language changes.
use std::{collections::BTreeMap, sync::Arc};

const KEYS: [&str; 7] = [
    "progress_paused", "progress_stopping", "progress_retry", "progress_exists",
    "shelf_copy_to", "progress_details", "progress_arch_cancel",
];

#[rustfmt::skip]
const ROWS: [(&str, [&str; 7]); 40] = [
    ("tr", ["Duraklatıldı", "Durduruluyor", "Yeniden dene", "Dosya zaten var", "Klasöre kopyala", "Ayrıntılar", "İndirme iptal edildi. Başka paket yüklemeden önce tam güncelleme yapın."]),
    ("en", ["Paused", "Stopping", "Retry", "File already exists", "Copy to folder", "Details", "Download cancelled. Run a full upgrade before installing other packages."]),
    ("de", ["Pausiert", "Wird gestoppt", "Erneut versuchen", "Datei existiert bereits", "In Ordner kopieren", "Details", "Download abgebrochen. Vor weiteren Installationen das System vollständig aktualisieren."]),
    ("fr", ["En pause", "Arrêt en cours", "Réessayer", "Le fichier existe déjà", "Copier dans le dossier", "Détails", "Téléchargement annulé. Mettre le système à jour avant d’installer d’autres paquets."]),
    ("es", ["En pausa", "Deteniendo", "Reintentar", "El archivo ya existe", "Copiar a carpeta", "Detalles", "Descarga cancelada. Actualiza todo el sistema antes de instalar otros paquetes."]),
    ("it", ["In pausa", "Arresto in corso", "Riprova", "Il file esiste già", "Copia nella cartella", "Dettagli", "Download annullato. Aggiorna il sistema prima di installare altri pacchetti."]),
    ("pt", ["Em pausa", "A parar", "Tentar novamente", "O ficheiro já existe", "Copiar para a pasta", "Detalhes", "Transferência cancelada. Atualize todo o sistema antes de instalar outros pacotes."]),
    ("ru", ["Приостановлено", "Остановка", "Повторить", "Файл уже существует", "Копировать в папку", "Подробности", "Загрузка отменена. Полностью обновите систему перед установкой других пакетов."]),
    ("uk", ["Призупинено", "Зупинення", "Повторити", "Файл уже існує", "Копіювати до теки", "Подробиці", "Завантаження скасовано. Повністю оновіть систему перед установленням інших пакунків."]),
    ("pl", ["Wstrzymano", "Zatrzymywanie", "Ponów", "Plik już istnieje", "Kopiuj do folderu", "Szczegóły", "Anulowano pobieranie. Zaktualizuj cały system przed instalacją innych pakietów."]),
    ("nl", ["Gepauzeerd", "Stoppen", "Opnieuw proberen", "Bestand bestaat al", "Kopiëren naar map", "Details", "Download geannuleerd. Werk het hele systeem bij voordat u andere pakketten installeert."]),
    ("sv", ["Pausad", "Stoppar", "Försök igen", "Filen finns redan", "Kopiera till mapp", "Detaljer", "Hämtningen avbröts. Uppdatera hela systemet innan andra paket installeras."]),
    ("no", ["Satt på pause", "Stopper", "Prøv igjen", "Filen finnes allerede", "Kopier til mappe", "Detaljer", "Nedlastingen ble avbrutt. Oppgrader hele systemet før du installerer andre pakker."]),
    ("da", ["Sat på pause", "Stopper", "Prøv igen", "Filen findes allerede", "Kopiér til mappe", "Detaljer", "Download annulleret. Opgrader hele systemet før installation af andre pakker."]),
    ("fi", ["Keskeytetty", "Pysäytetään", "Yritä uudelleen", "Tiedosto on jo olemassa", "Kopioi kansioon", "Tiedot", "Lataus peruttiin. Päivitä koko järjestelmä ennen muiden pakettien asentamista."]),
    ("cs", ["Pozastaveno", "Zastavování", "Zkusit znovu", "Soubor již existuje", "Kopírovat do složky", "Podrobnosti", "Stahování zrušeno. Před instalací dalších balíčků aktualizujte celý systém."]),
    ("sk", ["Pozastavené", "Zastavuje sa", "Skúsiť znova", "Súbor už existuje", "Kopírovať do priečinka", "Podrobnosti", "Sťahovanie zrušené. Pred inštaláciou ďalších balíkov aktualizujte celý systém."]),
    ("hu", ["Szüneteltetve", "Leállítás", "Újra", "A fájl már létezik", "Másolás mappába", "Részletek", "Letöltés megszakítva. Más csomagok telepítése előtt frissítse a teljes rendszert."]),
    ("ro", ["În pauză", "Se oprește", "Reîncearcă", "Fișierul există deja", "Copiază în dosar", "Detalii", "Descărcare anulată. Actualizează întregul sistem înainte de a instala alte pachete."]),
    ("el", ["Σε παύση", "Διακοπή", "Δοκιμή ξανά", "Το αρχείο υπάρχει ήδη", "Αντιγραφή σε φάκελο", "Λεπτομέρειες", "Η λήψη ακυρώθηκε. Αναβαθμίστε όλο το σύστημα πριν εγκαταστήσετε άλλα πακέτα."]),
    ("bg", ["На пауза", "Спиране", "Опитай отново", "Файлът вече съществува", "Копиране в папка", "Подробности", "Изтеглянето е отменено. Обновете цялата система, преди да инсталирате други пакети."]),
    ("sr", ["Паузирано", "Заустављање", "Понови", "Датотека већ постоји", "Копирај у фасциклу", "Детаљи", "Преузимање је отказано. Ажурирајте цео систем пре инсталације других пакета."]),
    ("hr", ["Pauzirano", "Zaustavljanje", "Pokušaj ponovno", "Datoteka već postoji", "Kopiraj u mapu", "Pojedinosti", "Preuzimanje otkazano. Ažurirajte cijeli sustav prije instaliranja drugih paketa."]),
    ("az", ["Dayandırılıb", "Dayandırılır", "Yenidən cəhd et", "Fayl artıq var", "Qovluğa köçür", "Təfərrüatlar", "Endirmə ləğv edildi. Digər paketləri quraşdırmadan əvvəl sistemi tam yeniləyin."]),
    ("kk", ["Кідіртілді", "Тоқтатылуда", "Қайталау", "Файл бар", "Қалтаға көшіру", "Толығырақ", "Жүктеу тоқтатылды. Басқа пакеттерді орнатпас бұрын жүйені толық жаңартыңыз."]),
    ("uz", ["Pauzada", "To‘xtatilmoqda", "Qayta urinish", "Fayl allaqachon mavjud", "Jildga nusxalash", "Tafsilotlar", "Yuklash bekor qilindi. Boshqa paketlarni o‘rnatishdan oldin tizimni to‘liq yangilang."]),
    ("ar", ["متوقف مؤقتًا", "جارٍ الإيقاف", "إعادة المحاولة", "الملف موجود بالفعل", "نسخ إلى مجلد", "التفاصيل", "أُلغي التنزيل. حدّث النظام بالكامل قبل تثبيت حزم أخرى."]),
    ("fa", ["مکث شده", "در حال توقف", "تلاش دوباره", "پرونده از قبل وجود دارد", "کپی در پوشه", "جزئیات", "بارگیری لغو شد. پیش از نصب بسته‌های دیگر سیستم را کامل به‌روز کنید."]),
    ("he", ["מושהה", "עוצר", "ניסיון חוזר", "הקובץ כבר קיים", "העתקה לתיקייה", "פרטים", "ההורדה בוטלה. יש לעדכן את כל המערכת לפני התקנת חבילות אחרות."]),
    ("hi", ["रोका गया", "रोक रहे हैं", "फिर कोशिश करें", "फ़ाइल पहले से मौजूद है", "फ़ोल्डर में कॉपी करें", "विवरण", "डाउनलोड रद्द हुआ। अन्य पैकेज स्थापित करने से पहले पूरा सिस्टम अपडेट करें।"]),
    ("bn", ["বিরতিতে", "থামানো হচ্ছে", "আবার চেষ্টা করুন", "ফাইলটি ইতিমধ্যে আছে", "ফোল্ডারে কপি করুন", "বিস্তারিত", "ডাউনলোড বাতিল হয়েছে। অন্য প্যাকেজ ইনস্টল করার আগে সিস্টেম সম্পূর্ণ আপডেট করুন।"]),
    ("ur", ["عارضی توقف", "روکا جا رہا ہے", "دوبارہ کوشش", "فائل پہلے سے موجود ہے", "فولڈر میں نقل کریں", "تفصیلات", "ڈاؤن لوڈ منسوخ ہوا۔ دیگر پیکیج نصب کرنے سے پہلے پورا سسٹم اپ ڈیٹ کریں۔"]),
    ("id", ["Dijeda", "Menghentikan", "Coba lagi", "Berkas sudah ada", "Salin ke folder", "Rincian", "Unduhan dibatalkan. Perbarui seluruh sistem sebelum memasang paket lain."]),
    ("ms", ["Dijeda", "Menghentikan", "Cuba lagi", "Fail sudah wujud", "Salin ke folder", "Butiran", "Muat turun dibatalkan. Kemas kini seluruh sistem sebelum memasang pakej lain."]),
    ("vi", ["Đã tạm dừng", "Đang dừng", "Thử lại", "Tệp đã tồn tại", "Chép vào thư mục", "Chi tiết", "Đã hủy tải xuống. Hãy cập nhật toàn bộ hệ thống trước khi cài gói khác."]),
    ("th", ["หยุดชั่วคราว", "กำลังหยุด", "ลองอีกครั้ง", "มีไฟล์นี้อยู่แล้ว", "คัดลอกไปยังโฟลเดอร์", "รายละเอียด", "ยกเลิกการดาวน์โหลดแล้ว โปรดอัปเกรดทั้งระบบก่อนติดตั้งแพ็กเกจอื่น"]),
    ("ko", ["일시 정지됨", "중지 중", "다시 시도", "파일이 이미 있습니다", "폴더에 복사", "세부 정보", "다운로드가 취소되었습니다. 다른 패키지를 설치하기 전에 전체 시스템을 업데이트하세요."]),
    ("ja", ["一時停止中", "停止中", "再試行", "同名のファイルがあります", "フォルダーにコピー", "詳細", "ダウンロードをキャンセルしました。他のパッケージをインストールする前にシステム全体を更新してください。"]),
    ("zh_CN", ["已暂停", "正在停止", "重试", "文件已存在", "复制到文件夹", "详情", "下载已取消。请先完整升级系统，再安装其他软件包。"]),
    ("zh_TW", ["已暫停", "正在停止", "重試", "檔案已存在", "複製到資料夾", "詳細資料", "已取消下載。請先完整升級系統，再安裝其他套件。"]),
];

#[rustfmt::skip]
const TOOL_KEYS: [&str; 19] = ["cal_once", "cal_daily", "cal_weekly", "cal_monthly", "cal_yearly", "cal_snooze", "cal_import", "cal_export", "cal_skipped", "cal_one", "cal_series", "quick_reply", "quiet_hour", "item_link", "task_tree", "file_location", "monitor_profiles", "forget_wifi", "share_wifi"];
#[rustfmt::skip]
const TOOLS: [(&str,[&str; 19]);40] = [
    ("tr",["Bir kez", "Günlük", "Haftalık", "Aylık", "Yıllık", "10 dakika ertele", "İçe aktar", "Dışa aktar", "Atlanan", "Bu günü sil", "Seriyi sil", "Yanıtla", "1 saat sustur", "Bağlantı", "Süreç ağacı", "Dosya konumu", "Profiller", "Ağı unut", "Parolayı QR ile göster"]),
    ("en",["Once", "Daily", "Weekly", "Monthly", "Yearly", "Snooze 10 min", "Import", "Export", "Skipped", "Delete this date", "Delete series", "Reply", "Mute for 1 hour", "Link", "Process tree", "File location", "Profiles", "Forget network", "Show password as QR"]),
    ("de",["Einmal", "Täglich", "Wöchentlich", "Monatlich", "Jährlich", "10 Min. später", "Importieren", "Exportieren", "Übersprungen", "Termin löschen", "Serie löschen", "Antworten", "1 Std. stumm", "Link", "Prozessbaum", "Dateipfad", "Profile", "Netz vergessen", "Passwort als QR zeigen"]),
    ("fr",["Une fois", "Chaque jour", "Par semaine", "Par mois", "Par an", "Reporter de 10 min", "Importer", "Exporter", "Ignorés", "Supprimer ce jour", "Supprimer la série", "Répondre", "Muet 1 h", "Lien", "Arbre des processus", "Emplacement", "Profils", "Oublier le réseau", "Afficher le mot de passe en QR"]),
    ("es",["Una vez", "Diario", "Semanal", "Mensual", "Anual", "Posponer 10 min", "Importar", "Exportar", "Omitidos", "Borrar este día", "Borrar serie", "Responder", "Silenciar 1 h", "Enlace", "Árbol de procesos", "Ubicación", "Perfiles", "Olvidar red", "Mostrar contraseña en QR"]),
    ("it",["Una volta", "Ogni giorno", "Settimanale", "Mensile", "Annuale", "Rinvia di 10 min", "Importa", "Esporta", "Ignorati", "Elimina la data", "Elimina serie", "Rispondi", "Silenzia 1 ora", "Link", "Albero processi", "Percorso", "Profili", "Dimentica rete", "Mostra password in QR"]),
    ("pt",["Uma vez", "Diário", "Semanal", "Mensal", "Anual", "Adiar 10 min", "Importar", "Exportar", "Ignorados", "Excluir este dia", "Excluir série", "Responder", "Silenciar 1 h", "Link", "Árvore de processos", "Local do arquivo", "Perfis", "Esquecer rede", "Mostrar senha em QR"]),
    ("ru",["Один раз", "Ежедневно", "Еженедельно", "Ежемесячно", "Ежегодно", "Отложить на 10 мин", "Импорт", "Экспорт", "Пропущено", "Удалить дату", "Удалить серию", "Ответить", "Звук выкл. на 1 ч", "Ссылка", "Дерево процессов", "Путь к файлу", "Профили", "Забыть сеть", "Показать пароль в QR"]),
    ("uk",["Один раз", "Щодня", "Щотижня", "Щомісяця", "Щороку", "Відкласти на 10 хв", "Імпорт", "Експорт", "Пропущено", "Видалити дату", "Видалити серію", "Відповісти", "Без звуку 1 год", "Посилання", "Дерево процесів", "Шлях до файлу", "Профілі", "Забути мережу", "Показати пароль у QR"]),
    ("pl",["Raz", "Codziennie", "Co tydzień", "Co miesiąc", "Co rok", "Odłóż na 10 min", "Importuj", "Eksportuj", "Pominięte", "Usuń ten dzień", "Usuń serię", "Odpowiedz", "Wycisz na 1 godz.", "Łącze", "Drzewo procesów", "Położenie pliku", "Profile", "Zapomnij sieć", "Pokaż hasło jako QR"]),
    ("nl",["Eenmalig", "Dagelijks", "Wekelijks", "Maandelijks", "Jaarlijks", "10 min uitstellen", "Importeren", "Exporteren", "Overgeslagen", "Deze dag wissen", "Reeks wissen", "Antwoorden", "1 uur dempen", "Link", "Procesboom", "Bestandslocatie", "Profielen", "Netwerk vergeten", "Wachtwoord als QR tonen"]),
    ("sv",["En gång", "Dagligen", "Veckovis", "Månadsvis", "Årligen", "Skjut upp 10 min", "Importera", "Exportera", "Överhoppade", "Ta bort datum", "Ta bort serie", "Svara", "Tysta 1 timme", "Länk", "Processträd", "Filsökväg", "Profiler", "Glöm nätverk", "Visa lösenord som QR"]),
    ("no",["Én gang", "Daglig", "Ukentlig", "Månedlig", "Årlig", "Utsett 10 min", "Importer", "Eksporter", "Hoppet over", "Slett dato", "Slett serie", "Svar", "Demp i 1 time", "Lenke", "Prosesstre", "Filplassering", "Profiler", "Glem nettverk", "Vis passord som QR"]),
    ("da",["Én gang", "Dagligt", "Ugentligt", "Månedligt", "Årligt", "Udsæt 10 min", "Importér", "Eksportér", "Sprunget over", "Slet dato", "Slet serie", "Svar", "Lydløs i 1 time", "Link", "Procestræ", "Filplacering", "Profiler", "Glem netværk", "Vis kode som QR"]),
    ("fi",["Kerran", "Päivittäin", "Viikoittain", "Kuukausittain", "Vuosittain", "Torkuta 10 min", "Tuo", "Vie", "Ohitettu", "Poista päivä", "Poista sarja", "Vastaa", "Mykistä 1 h", "Linkki", "Prosessipuu", "Tiedoston sijainti", "Profiilit", "Unohda verkko", "Näytä salasana QR-koodina"]),
    ("cs",["Jednou", "Denně", "Týdně", "Měsíčně", "Ročně", "Odložit o 10 min", "Importovat", "Exportovat", "Přeskočeno", "Smazat den", "Smazat řadu", "Odpovědět", "Ztišit na 1 h", "Odkaz", "Strom procesů", "Umístění souboru", "Profily", "Zapomenout síť", "Zobrazit heslo jako QR"]),
    ("sk",["Raz", "Denne", "Týždenne", "Mesačne", "Ročne", "Odložiť o 10 min", "Importovať", "Exportovať", "Vynechané", "Zmazať deň", "Zmazať sériu", "Odpovedať", "Stíšiť na 1 h", "Odkaz", "Strom procesov", "Umiestnenie súboru", "Profily", "Zabudnúť sieť", "Zobraziť heslo ako QR"]),
    ("hu",["Egyszer", "Naponta", "Hetente", "Havonta", "Évente", "10 perc szundi", "Importálás", "Exportálás", "Kihagyva", "Nap törlése", "Sorozat törlése", "Válasz", "Némítás 1 órára", "Hivatkozás", "Folyamatfa", "Fájl helye", "Profilok", "Hálózat elfelejtése", "Jelszó QR-kódként"]),
    ("ro",["O dată", "Zilnic", "Săptămânal", "Lunar", "Anual", "Amână 10 min", "Importă", "Exportă", "Omise", "Șterge data", "Șterge seria", "Răspunde", "Silențios 1 oră", "Link", "Arbore procese", "Locație fișier", "Profiluri", "Uită rețeaua", "Arată parola în QR"]),
    ("el",["Μία φορά", "Καθημερινά", "Εβδομαδιαία", "Μηνιαία", "Ετήσια", "Αναβολή 10 λεπτά", "Εισαγωγή", "Εξαγωγή", "Παράλειψη", "Διαγραφή ημέρας", "Διαγραφή σειράς", "Απάντηση", "Σίγαση 1 ώρα", "Σύνδεσμος", "Δέντρο διεργασιών", "Θέση αρχείου", "Προφίλ", "Διαγραφή δικτύου", "Κωδικός σε QR"]),
    ("bg",["Веднъж", "Дневно", "Седмично", "Месечно", "Годишно", "Отложи 10 мин", "Внасяне", "Изнасяне", "Пропуснати", "Изтрий датата", "Изтрий серията", "Отговор", "Без звук за 1 ч", "Връзка", "Дърво процеси", "Път до файла", "Профили", "Забрави мрежа", "Паролата като QR"]),
    ("sr",["Једном", "Дневно", "Недељно", "Месечно", "Годишње", "Одложи 10 мин", "Увези", "Извези", "Прескочено", "Обриши датум", "Обриши низ", "Одговори", "Утишај на 1 ч", "Веза", "Стабло процеса", "Путања датотеке", "Профили", "Заборави мрежу", "Лозинка као QR"]),
    ("hr",["Jednom", "Dnevno", "Tjedno", "Mjesečno", "Godišnje", "Odgodi 10 min", "Uvezi", "Izvezi", "Preskočeno", "Izbriši dan", "Izbriši niz", "Odgovori", "Utišaj na 1 h", "Poveznica", "Stablo procesa", "Lokacija datoteke", "Profili", "Zaboravi mrežu", "Prikaži lozinku kao QR"]),
    ("az",["Bir dəfə", "Gündəlik", "Həftəlik", "Aylıq", "İllik", "10 dəq təxirə sal", "İdxal", "İxrac", "Keçildi", "Günü sil", "Seriyanı sil", "Cavabla", "1 saat susdur", "Keçid", "Proses ağacı", "Fayl yeri", "Profillər", "Şəbəkəni unut", "Şifrəni QR ilə göstər"]),
    ("kk",["Бір рет", "Күн сайын", "Апта сайын", "Ай сайын", "Жыл сайын", "10 мин кейін", "Импорт", "Экспорт", "Өткізілді", "Күнді жою", "Қатарды жою", "Жауап беру", "1 сағ үнсіз", "Сілтеме", "Процесс ағашы", "Файл орны", "Профильдер", "Желіні ұмыту", "Құпиясөзді QR көрсету"]),
    ("uz",["Bir marta", "Kunlik", "Haftalik", "Oylik", "Yillik", "10 daqiqaga kechiktirish", "Import", "Eksport", "O‘tkazildi", "Kunni o‘chirish", "Qatorni o‘chirish", "Javob", "1 soat jim", "Havola", "Jarayonlar daraxti", "Fayl joyi", "Profillar", "Tarmoqni unutish", "Kalitni QR qilish"]),
    ("ar",["مرة", "يومي", "أسبوعي", "شهري", "سنوي", "تأجيل ١٠ دقائق", "استيراد", "تصدير", "تم تخطيها", "حذف هذا اليوم", "حذف السلسلة", "رد", "كتم ساعة", "رابط", "شجرة العمليات", "موقع الملف", "ملفات التعريف", "نسيان الشبكة", "عرض كلمة المرور برمز QR"]),
    ("fa",["یک‌بار", "روزانه", "هفتگی", "ماهانه", "سالانه", "تعویق ۱۰ دقیقه", "ورود", "خروجی", "رد شده", "حذف این روز", "حذف مجموعه", "پاسخ", "سکوت ۱ ساعت", "پیوند", "درخت فرایند", "محل پرونده", "نمایه‌ها", "فراموشی شبکه", "نمایش رمز با QR"]),
    ("he",["פעם אחת", "יומי", "שבועי", "חודשי", "שנתי", "דחייה ב־10 דקות", "ייבוא", "ייצוא", "דילוגים", "מחיקת היום", "מחיקת הסדרה", "תשובה", "השתקה לשעה", "קישור", "עץ תהליכים", "מיקום קובץ", "פרופילים", "שכח רשת", "הצגת סיסמה ב־QR"]),
    ("hi",["एक बार", "दैनिक", "साप्ताहिक", "मासिक", "वार्षिक", "10 मिनट टालें", "आयात", "निर्यात", "छोड़े गए", "यह दिन हटाएँ", "श्रृंखला हटाएँ", "उत्तर", "१ घंटे मौन", "लिंक", "प्रक्रिया वृक्ष", "फ़ाइल स्थान", "प्रोफ़ाइल", "नेटवर्क भूलें", "पासवर्ड QR में दिखाएँ"]),
    ("bn",["একবার", "দৈনিক", "সাপ্তাহিক", "মাসিক", "বার্ষিক", "১০ মিনিট পিছিয়ে দিন", "আমদানি", "রপ্তানি", "বাদ", "দিন মুছুন", "সিরিজ মুছুন", "উত্তর", "১ ঘণ্টা নীরব", "লিংক", "প্রক্রিয়া বৃক্ষ", "ফাইলের স্থান", "প্রোফাইল", "নেটওয়ার্ক ভুলুন", "QR-এ পাসওয়ার্ড"]),
    ("ur",["ایک بار", "روزانہ", "ہفتہ وار", "ماہانہ", "سالانہ", "۱۰ منٹ ملتوی", "درآمد", "برآمد", "نظرانداز", "یہ دن حذف کریں", "سلسلہ حذف کریں", "جواب", "ایک گھنٹہ خاموش", "لنک", "عمل کا درخت", "فائل کا مقام", "پروفائل", "نیٹ ورک بھولیں", "پاس ورڈ بطور QR"]),
    ("id",["Sekali", "Harian", "Mingguan", "Bulanan", "Tahunan", "Tunda 10 menit", "Impor", "Ekspor", "Dilewati", "Hapus hari ini", "Hapus seri", "Balas", "Bisukan 1 jam", "Tautan", "Pohon proses", "Lokasi berkas", "Profil", "Lupakan jaringan", "Tampilkan sandi QR"]),
    ("ms",["Sekali", "Harian", "Mingguan", "Bulanan", "Tahunan", "Tunda 10 min", "Import", "Eksport", "Dilangkau", "Padam hari ini", "Padam siri", "Balas", "Senyap 1 jam", "Pautan", "Pohon proses", "Lokasi fail", "Profil", "Lupakan rangkaian", "Tunjuk kata laluan QR"]),
    ("vi",["Một lần", "Hằng ngày", "Hằng tuần", "Hằng tháng", "Hằng năm", "Hoãn 10 phút", "Nhập", "Xuất", "Bỏ qua", "Xóa ngày", "Xóa chuỗi", "Trả lời", "Tắt tiếng 1 giờ", "Liên kết", "Cây tiến trình", "Vị trí tệp", "Hồ sơ", "Quên mạng", "Hiện mật khẩu QR"]),
    ("th",["ครั้งเดียว", "รายวัน", "รายสัปดาห์", "รายเดือน", "รายปี", "เลื่อน 10 นาที", "นำเข้า", "ส่งออก", "ข้าม", "ลบวันนี้", "ลบชุด", "ตอบกลับ", "ปิดเสียง 1 ชม.", "ลิงก์", "ผังกระบวนการ", "ตำแหน่งไฟล์", "โปรไฟล์", "ลืมเครือข่าย", "แสดงรหัสผ่าน QR"]),
    ("ko",["한 번", "매일", "매주", "매월", "매년", "10분 후 알림", "가져오기", "내보내기", "건너뜀", "이 날짜 삭제", "반복 삭제", "답장", "1시간 음소거", "링크", "프로세스 트리", "파일 위치", "프로필", "네트워크 삭제", "암호를 QR로 표시"]),
    ("ja",["1回", "毎日", "毎週", "毎月", "毎年", "10分後に再通知", "読み込み", "書き出し", "スキップ", "この日のみ削除", "繰り返しを削除", "返信", "1時間消音", "リンク", "プロセスツリー", "ファイルの場所", "プロファイル", "ネットワーク削除", "パスワードをQRで表示"]),
    ("zh_CN",["一次", "每天", "每周", "每月", "每年", "推迟10分钟", "导入", "导出", "已跳过", "仅删除当天", "删除系列", "回复", "静音1小时", "链接", "进程树", "文件位置", "配置", "忘记网络", "用二维码显示密码"]),
    ("zh_TW",["一次", "每天", "每週", "每月", "每年", "延後10分鐘", "匯入", "匯出", "已略過", "只刪除當天", "刪除系列", "回覆", "靜音1小時", "連結", "程序樹", "檔案位置", "設定檔", "忘記網路", "用 QR 碼顯示密碼"]),
];

pub(super) fn for_daemon(lang: &str) -> Arc<BTreeMap<String, String>> {
    let code = match lang.trim() {
        "" => "tr",
        code => code,
    };
    let mut out = dynais_core::i18n::get_translations(code);
    let row = ROWS.iter().find(|r| r.0 == code).unwrap_or(&ROWS[1]);
    out.extend(
        KEYS.into_iter()
            .zip(row.1)
            .map(|(k, v)| (k.into(), v.into())),
    );
    let tools = TOOLS.iter().find(|row| row.0 == code).unwrap_or(&TOOLS[1]);
    out.extend(TOOL_KEYS.into_iter().zip(tools.1).map(|(k,v)|(k.into(),v.into())));
    Arc::new(out)
}

#[test]
fn complete_transfer_translations() {
    for (code, _) in dynais_core::i18n::LANGUAGES {
        assert!(TOOLS.iter().any(|(key, row)| key == code && row.iter().all(|s| !s.is_empty())));
        assert!(ROWS
            .iter()
            .any(|(key, row)| key == code && row.iter().all(|s| !s.is_empty())));
    }
}
