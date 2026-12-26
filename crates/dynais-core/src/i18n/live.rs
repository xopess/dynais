use std::collections::BTreeMap;

const KEYS: [&str; 21] = [
    "timer",
    "watch",
    "cs",
    "sound",
    "lap",
    "start",
    "done",
    "focus",
    "break",
    "mic",
    "camera",
    "screen",
    "mute",
    "unknown",
    "open",
    "eject",
    "error",
    "removed",
    "unavailable",
    "reset",
    "minute",
];

#[rustfmt::skip]
const PACKS: &[(&str,[&str;21])] = &[
    ("tr",["Zamanlayıcı","Kronometre","Saliseleri göster","Bitiş sesi","Tur","Başlat","Süre doldu","Odak","Mola","Mikrofon","Kamera","Ekran paylaşımı","Sustur","Bilinmeyen uygulama","Dosyalarda Aç","Güvenli Çıkar","İşlem başarısız","Çıkarılabilir","İzleme kullanılamıyor","Sıfırla","dk"]),
    ("en",["Timer","Stopwatch","Show hundredths","End sound","Lap","Start","Time is up","Focus","Break","Microphone","Camera","Screen sharing","Mute","Unknown app","Open in Files","Safely eject","Action failed","Safe to remove","Monitoring unavailable","Reset","min"]),
    ("de",["Timer","Stoppuhr","Hundertstel anzeigen","Endsignal","Runde","Start","Zeit abgelaufen","Fokus","Pause","Mikrofon","Kamera","Bildschirmfreigabe","Stummschalten","Unbekannte App","In Dateien öffnen","Sicher auswerfen","Aktion fehlgeschlagen","Entfernen möglich","Überwachung nicht verfügbar","Zurücksetzen","Min."]),
    ("fr",["Minuteur","Chronomètre","Afficher les centièmes","Son de fin","Tour","Démarrer","Temps écoulé","Concentration","Pause","Microphone","Caméra","Partage d’écran","Couper","Appli inconnue","Ouvrir dans Fichiers","Éjecter","Échec de l’action","Retrait possible","Suivi indisponible","Réinitialiser","min"]),
    ("es",["Temporizador","Cronómetro","Mostrar centésimas","Sonido final","Vuelta","Iniciar","Tiempo agotado","Enfoque","Descanso","Micrófono","Cámara","Compartir pantalla","Silenciar","Aplicación desconocida","Abrir en Archivos","Expulsar","Error de operación","Se puede retirar","Supervisión no disponible","Reiniciar","min"]),
    ("it",["Timer","Cronometro","Mostra centesimi","Suono finale","Giro","Avvia","Tempo scaduto","Concentrazione","Pausa","Microfono","Fotocamera","Condivisione schermo","Disattiva audio","App sconosciuta","Apri in File","Espelli","Operazione non riuscita","Rimozione sicura","Monitoraggio non disponibile","Azzera","min"]),
    ("pt",["Temporizador","Cronómetro","Mostrar centésimos","Som de fim","Volta","Iniciar","Tempo esgotado","Foco","Pausa","Microfone","Câmara","Partilha de ecrã","Silenciar","Aplicação desconhecida","Abrir em Ficheiros","Ejetar","Falha na operação","Pode remover","Monitorização indisponível","Reiniciar","min"]),
    ("ru",["Таймер","Секундомер","Показать сотые","Сигнал окончания","Круг","Старт","Время вышло","Фокус","Перерыв","Микрофон","Камера","Показ экрана","Выключить звук","Неизвестное приложение","Открыть в Файлах","Извлечь","Ошибка действия","Можно извлечь","Наблюдение недоступно","Сбросить","мин"]),
    ("uk",["Таймер","Секундомір","Показати соті","Звук завершення","Коло","Старт","Час вийшов","Фокус","Перерва","Мікрофон","Камера","Показ екрана","Вимкнути звук","Невідома програма","Відкрити у Файлах","Вилучити","Помилка дії","Можна від’єднати","Моніторинг недоступний","Скинути","хв"]),
    ("pl",["Minutnik","Stoper","Pokaż setne sekundy","Dźwięk końcowy","Okrążenie","Start","Czas minął","Skupienie","Przerwa","Mikrofon","Kamera","Udostępnianie ekranu","Wycisz","Nieznana aplikacja","Otwórz w Plikach","Wysuń","Operacja nieudana","Można odłączyć","Monitorowanie niedostępne","Wyzeruj","min"]),
    ("nl",["Timer","Stopwatch","Toon honderdsten","Eindsignaal","Ronde","Start","Tijd is om","Focus","Pauze","Microfoon","Camera","Scherm delen","Dempen","Onbekende app","Open in Bestanden","Veilig uitwerpen","Actie mislukt","Veilig te verwijderen","Bewaking niet beschikbaar","Opnieuw instellen","min"]),
    ("sv",["Timer","Stoppur","Visa hundradelar","Slutljud","Varv","Starta","Tiden är ute","Fokus","Paus","Mikrofon","Kamera","Skärmdelning","Tysta","Okänd app","Öppna i Filer","Mata ut","Åtgärden misslyckades","Kan tas bort","Övervakning saknas","Nollställ","min"]),
    ("no",["Tidtaker","Stoppeklokke","Vis hundredeler","Sluttlyd","Runde","Start","Tiden er ute","Fokus","Pause","Mikrofon","Kamera","Skjermdeling","Demp","Ukjent app","Åpne i Filer","Løs ut","Handlingen mislyktes","Kan fjernes","Overvåking utilgjengelig","Nullstill","min"]),
    ("da",["Timer","Stopur","Vis hundrededele","Slutlyd","Omgang","Start","Tiden er gået","Fokus","Pause","Mikrofon","Kamera","Skærmdeling","Slå lyd fra","Ukendt app","Åbn i Filer","Skub ud","Handlingen mislykkedes","Kan fjernes","Overvågning ikke tilgængelig","Nulstil","min"]),
    ("fi",["Ajastin","Sekuntikello","Näytä sadasosat","Loppuääni","Kierros","Aloita","Aika loppui","Keskittyminen","Tauko","Mikrofoni","Kamera","Näytön jako","Mykistä","Tuntematon sovellus","Avaa Tiedostoissa","Poista turvallisesti","Toiminto epäonnistui","Voidaan irrottaa","Seuranta ei ole käytettävissä","Nollaa","min"]),
    ("cs",["Časovač","Stopky","Zobrazit setiny","Zvuk konce","Kolo","Spustit","Čas vypršel","Soustředění","Přestávka","Mikrofon","Kamera","Sdílení obrazovky","Ztlumit","Neznámá aplikace","Otevřít v Souborech","Vysunout","Akce selhala","Lze odebrat","Sledování není k dispozici","Vynulovat","min"]),
    ("sk",["Časovač","Stopky","Zobraziť stotiny","Zvuk konca","Kolo","Spustiť","Čas vypršal","Sústredenie","Prestávka","Mikrofón","Kamera","Zdieľanie obrazovky","Stíšiť","Neznáma aplikácia","Otvoriť v Súboroch","Vysunúť","Akcia zlyhala","Možno odpojiť","Sledovanie nie je dostupné","Vynulovať","min"]),
    ("hu",["Időzítő","Stopper","Századmásodpercek","Jelzőhang","Kör","Indítás","Lejárt az idő","Fókusz","Szünet","Mikrofon","Kamera","Képernyőmegosztás","Némítás","Ismeretlen alkalmazás","Megnyitás a Fájlokban","Kiadás","Sikertelen művelet","Eltávolítható","A megfigyelés nem érhető el","Nullázás","perc"]),
    ("ro",["Temporizator","Cronometru","Arată sutimile","Sunet final","Tură","Pornește","Timpul a expirat","Concentrare","Pauză","Microfon","Cameră","Partajare ecran","Dezactivează sunetul","Aplicație necunoscută","Deschide în Fișiere","Ejectează","Acțiune eșuată","Poate fi scos","Monitorizare indisponibilă","Resetează","min"]),
    ("el",["Αντίστροφη μέτρηση","Χρονόμετρο","Εμφάνιση εκατοστών","Ήχος λήξης","Γύρος","Έναρξη","Τέλος χρόνου","Συγκέντρωση","Διάλειμμα","Μικρόφωνο","Κάμερα","Κοινή χρήση οθόνης","Σίγαση","Άγνωστη εφαρμογή","Άνοιγμα στα Αρχεία","Εξαγωγή","Αποτυχία ενέργειας","Ασφαλής αφαίρεση","Η παρακολούθηση δεν είναι διαθέσιμη","Μηδενισμός","λεπ."]),
    ("bg",["Таймер","Хронометър","Показване на стотни","Звук при край","Обиколка","Старт","Времето изтече","Фокус","Почивка","Микрофон","Камера","Споделяне на екран","Заглушаване","Непознато приложение","Отваряне във Файлове","Изваждане","Неуспешно действие","Може да се извади","Наблюдението не е налично","Нулиране","мин"]),
    ("sr",["Тајмер","Штоперица","Прикажи стотинке","Звук на крају","Круг","Покрени","Време је истекло","Фокус","Пауза","Микрофон","Камера","Дељење екрана","Утишај","Непозната апликација","Отвори у Датотекама","Избаци","Радња није успела","Може да се уклони","Надгледање није доступно","Ресетуј","мин"]),
    ("hr",["Odbrojavanje","Štoperica","Prikaži stotinke","Završni zvuk","Krug","Pokreni","Vrijeme je isteklo","Fokus","Stanka","Mikrofon","Kamera","Dijeljenje zaslona","Utišaj","Nepoznata aplikacija","Otvori u Datotekama","Izbaci","Radnja nije uspjela","Može se ukloniti","Nadzor nije dostupan","Poništi","min"]),
    ("az",["Taymer","Saniyəölçən","Saniyənin yüzdə birini göstər","Bitmə səsi","Dövrə","Başla","Vaxt bitdi","Diqqət","Fasilə","Mikrofon","Kamera","Ekran paylaşımı","Səssizə al","Naməlum tətbiq","Fayllarda aç","Təhlükəsiz çıxar","Əməliyyat alınmadı","Çıxarmaq olar","İzləmə əlçatan deyil","Sıfırla","dəq"]),
    ("kk",["Таймер","Секундомер","Секундтың жүздік бөлігін көрсету","Аяқталу дыбысы","Айналым","Бастау","Уақыт аяқталды","Зейін","Үзіліс","Микрофон","Камера","Экранды бөлісу","Дыбысты өшіру","Белгісіз қолданба","Файлдарда ашу","Қауіпсіз шығару","Әрекет орындалмады","Шығаруға болады","Бақылау қолжетімсіз","Нөлдеу","мин"]),
    ("uz",["Taymer","Sekundomer","Soniyaning yuzdan birini ko‘rsatish","Yakun ovozi","Davra","Boshlash","Vaqt tugadi","Diqqat","Tanaffus","Mikrofon","Kamera","Ekranni ulashish","Ovozni o‘chirish","Noma’lum ilova","Fayllarda ochish","Xavfsiz chiqarish","Amal bajarilmadi","Chiqarish mumkin","Kuzatish mavjud emas","Tiklash","daq"]),
    ("ar",["المؤقت","ساعة الإيقاف","إظهار أجزاء المئة","صوت الانتهاء","دورة","بدء","انتهى الوقت","تركيز","استراحة","الميكروفون","الكاميرا","مشاركة الشاشة","كتم","تطبيق غير معروف","فتح في الملفات","إخراج آمن","تعذرت العملية","يمكن الإزالة بأمان","المراقبة غير متاحة","تصفير","د"]),
    ("fa",["زمان‌سنج","کرنومتر","نمایش صدم ثانیه","صدای پایان","دور","شروع","زمان تمام شد","تمرکز","استراحت","میکروفون","دوربین","اشتراک صفحه","بی‌صدا","برنامه ناشناس","باز کردن در پرونده‌ها","خروج ایمن","عملیات ناموفق بود","قابل جداسازی","پایش در دسترس نیست","بازنشانی","دقیقه"]),
    ("he",["טיימר","שעון עצר","הצגת מאיות","צליל סיום","הקפה","התחלה","הזמן נגמר","ריכוז","הפסקה","מיקרופון","מצלמה","שיתוף מסך","השתקה","יישום לא מוכר","פתיחה בקבצים","הוצאה בטוחה","הפעולה נכשלה","אפשר להסיר בבטחה","הניטור אינו זמין","איפוס","דק׳"]),
    ("hi",["टाइमर","स्टॉपवॉच","शतांश दिखाएँ","समाप्ति ध्वनि","चक्कर","शुरू करें","समय समाप्त","एकाग्रता","विराम","माइक्रोफ़ोन","कैमरा","स्क्रीन साझा करना","म्यूट करें","अज्ञात ऐप","फ़ाइलों में खोलें","सुरक्षित निकालें","कार्रवाई विफल","अब निकाल सकते हैं","निगरानी उपलब्ध नहीं है","रीसेट करें","मि"]),
    ("bn",["টাইমার","স্টপওয়াচ","শতাংশ সেকেন্ড দেখান","শেষের শব্দ","ল্যাপ","শুরু","সময় শেষ","মনোযোগ","বিরতি","মাইক্রোফোন","ক্যামেরা","স্ক্রিন শেয়ার","নীরব করুন","অজানা অ্যাপ","ফাইলে খুলুন","নিরাপদে বের করুন","কাজ ব্যর্থ হয়েছে","সরানো নিরাপদ","পর্যবেক্ষণ উপলব্ধ নয়","রিসেট","মি"]),
    ("ur",["ٹائمر","اسٹاپ واچ","سیکنڈ کا سوواں حصہ دکھائیں","اختتامی آواز","چکر","شروع","وقت ختم","توجہ","وقفہ","مائیکروفون","کیمرا","اسکرین کا اشتراک","خاموش کریں","نامعلوم ایپ","فائلوں میں کھولیں","محفوظ اخراج","عمل ناکام ہوا","نکالنا محفوظ ہے","نگرانی دستیاب نہیں","دوبارہ سیٹ کریں","منٹ"]),
    ("id",["Pewaktu","Stopwatch","Tampilkan perseratus detik","Suara akhir","Putaran","Mulai","Waktu habis","Fokus","Istirahat","Mikrofon","Kamera","Berbagi layar","Bisukan","Aplikasi tak dikenal","Buka di Berkas","Keluarkan","Tindakan gagal","Aman dilepas","Pemantauan tidak tersedia","Atur ulang","mnt"]),
    ("ms",["Pemasa","Jam randik","Tunjuk perseratus saat","Bunyi tamat","Pusingan","Mula","Masa tamat","Fokus","Rehat","Mikrofon","Kamera","Perkongsian skrin","Bisukan","Aplikasi tidak dikenali","Buka dalam Fail","Keluarkan","Tindakan gagal","Selamat ditanggalkan","Pemantauan tidak tersedia","Tetapkan semula","min"]),
    ("vi",["Hẹn giờ","Bấm giờ","Hiện phần trăm giây","Âm báo kết thúc","Vòng","Bắt đầu","Hết giờ","Tập trung","Nghỉ","Micrô","Máy ảnh","Chia sẻ màn hình","Tắt tiếng","Ứng dụng không rõ","Mở trong Tệp","Tháo an toàn","Thao tác thất bại","Có thể tháo","Không thể giám sát","Đặt lại","phút"]),
    ("th",["ตัวจับเวลา","นาฬิกาจับเวลา","แสดงเศษหนึ่งส่วนร้อยวินาที","เสียงเมื่อหมดเวลา","รอบ","เริ่ม","หมดเวลา","สมาธิ","พัก","ไมโครโฟน","กล้อง","แชร์หน้าจอ","ปิดเสียง","แอปที่ไม่รู้จัก","เปิดในไฟล์","นำออกอย่างปลอดภัย","ดำเนินการไม่สำเร็จ","ถอดได้อย่างปลอดภัย","ไม่สามารถตรวจสอบได้","รีเซ็ต","นาที"]),
    ("ko",["타이머","스톱워치","100분의 1초 표시","종료음","구간","시작","시간 종료","집중","휴식","마이크","카메라","화면 공유","음소거","알 수 없는 앱","파일에서 열기","안전하게 꺼내기","작업 실패","제거 가능","모니터링을 사용할 수 없음","초기화","분"]),
    ("ja",["タイマー","ストップウォッチ","100分の1秒を表示","終了音","ラップ","開始","時間です","集中","休憩","マイク","カメラ","画面共有","ミュート","不明なアプリ","ファイルで開く","安全に取り出す","操作に失敗しました","取り外せます","監視を利用できません","リセット","分"]),
    ("zh_CN",["计时器","秒表","显示百分之一秒","结束提示音","计次","开始","时间到","专注","休息","麦克风","摄像头","屏幕共享","静音","未知应用","在文件中打开","安全弹出","操作失败","可以安全移除","监测不可用","重置","分钟"]),
    ("zh_TW",["計時器","碼錶","顯示百分之一秒","結束提示音","計圈","開始","時間到","專注","休息","麥克風","相機","螢幕分享","靜音","未知應用程式","在檔案中開啟","安全退出","操作失敗","可安全移除","無法監測","重設","分鐘"]),
];

pub(super) fn insert(out: &mut BTreeMap<String, String>, code: &str) {
    let (_, pack) = PACKS
        .iter()
        .find(|(lang, _)| *lang == code)
        .unwrap_or(&PACKS[1]);
    for (key, value) in KEYS.into_iter().zip(pack) {
        out.insert(format!("live_{key}"), (*value).into());
    }
    out.insert("live_pomo".into(), "Pomodoro".into());
}

#[test]
fn every_locale_has_live_labels() {
    for &(lang, _) in super::LANGUAGES {
        let rows: Vec<_> = PACKS.iter().filter(|p| p.0 == lang).collect();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].1.iter().all(|v| !v.is_empty()));
    }
}
