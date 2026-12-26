use std::collections::BTreeMap;
const KEYS: [&str; 5] = [
    "cmd_exit",
    "cmd_signal",
    "synced_lyrics",
    "lyrics_consent",
    "spectrum_mix",
];
#[rustfmt::skip]
const PACKS:&[(&str,[&str;5])]=&[
    ("tr",["Çıkış","Sinyal","Senkronize şarkı sözleri","Başlık, sanatçı, albüm ve süre LRCLIB’e gönderilir. Kapatınca önbellek silinir.","Spektrum sistem ses çıkışının karışımını kullanır."]),
    ("en",["Exit","Signal","Synced lyrics","Title, artist, album and duration are sent to LRCLIB. Switching off clears the cache.","Spectrum uses the system audio mix."]),
    ("de",["Exitcode","Signal","Synchronisierte Liedtexte","Titel, Interpret, Album und Dauer gehen an LRCLIB. Ausschalten leert den Cache.","Das Spektrum nutzt den System-Audiomix."]),
    ("fr",["Sortie","Signal","Paroles synchronisées","Titre, artiste, album et durée sont envoyés à LRCLIB. La désactivation vide le cache.","Le spectre utilise le mixage audio du système."]),
    ("es",["Salida","Señal","Letras sincronizadas","Se envían título, artista, álbum y duración a LRCLIB. Al desactivar se borra la caché.","El espectro usa la mezcla de audio del sistema."]),
    ("it",["Uscita","Segnale","Testi sincronizzati","Titolo, artista, album e durata vengono inviati a LRCLIB. Disattivando si svuota la cache.","Lo spettro usa il mix audio di sistema."]),
    ("pt",["Saída","Sinal","Letras sincronizadas","Título, artista, álbum e duração são enviados ao LRCLIB. Desativar limpa a cache.","O espetro usa a mistura de áudio do sistema."]),
    ("ru",["Код выхода","Сигнал","Синхронный текст песни","Название, исполнитель, альбом и длительность отправляются в LRCLIB. При отключении кеш очищается.","Спектр использует общий аудиовыход системы."]),
    ("uk",["Код виходу","Сигнал","Синхронний текст пісні","Назва, виконавець, альбом і тривалість надсилаються до LRCLIB. Вимкнення очищає кеш.","Спектр використовує зведений звук системи."]),
    ("pl",["Kod wyjścia","Sygnał","Zsynchronizowany tekst","Tytuł, wykonawca, album i czas trwania trafiają do LRCLIB. Wyłączenie czyści pamięć podręczną.","Widmo używa miksu dźwięku systemowego."]),
    ("nl",["Afsluitcode","Signaal","Synchrone songteksten","Titel, artiest, album en duur gaan naar LRCLIB. Uitschakelen wist de cache.","Het spectrum gebruikt de audiomix van het systeem."]),
    ("sv",["Slutkod","Signal","Synkad låttext","Titel, artist, album och längd skickas till LRCLIB. Avstängning rensar cachen.","Spektrumet använder systemets ljudmix."]),
    ("no",["Sluttkode","Signal","Synkronisert sangtekst","Tittel, artist, album og varighet sendes til LRCLIB. Deaktivering tømmer hurtigbufferen.","Spekteret bruker systemets lydmiks."]),
    ("da",["Slutkode","Signal","Synkroniseret sangtekst","Titel, kunstner, album og varighed sendes til LRCLIB. Deaktivering rydder cachen.","Spektret bruger systemets lydmix."]),
    ("fi",["Paluukoodi","Signaali","Tahdistettu sanoitus","Nimi, esittäjä, albumi ja kesto lähetetään LRCLIBiin. Poistaminen käytöstä tyhjentää välimuistin.","Spektri käyttää järjestelmän äänimiksausta."]),
    ("cs",["Návratový kód","Signál","Synchronizovaný text","Název, interpret, album a délka se odesílají do LRCLIB. Vypnutí vymaže mezipaměť.","Spektrum používá systémový mix zvuku."]),
    ("sk",["Návratový kód","Signál","Synchronizovaný text","Názov, interpret, album a trvanie sa odosielajú do LRCLIB. Vypnutie vymaže vyrovnávaciu pamäť.","Spektrum používa systémový mix zvuku."]),
    ("hu",["Kilépési kód","Jelzés","Szinkronizált dalszöveg","A cím, előadó, album és időtartam az LRCLIB-hez kerül. Kikapcsoláskor a gyorsítótár törlődik.","A spektrum a rendszer hangkeverését használja."]),
    ("ro",["Cod de ieșire","Semnal","Versuri sincronizate","Titlul, artistul, albumul și durata sunt trimise la LRCLIB. Dezactivarea golește memoria cache.","Spectrul folosește mixul audio al sistemului."]),
    ("el",["Έξοδος","Σήμα","Συγχρονισμένοι στίχοι","Τίτλος, καλλιτέχνης, άλμπουμ και διάρκεια στέλνονται στο LRCLIB. Η απενεργοποίηση καθαρίζει την κρυφή μνήμη.","Το φάσμα χρησιμοποιεί τη μίξη ήχου του συστήματος."]),
    ("bg",["Изходен код","Сигнал","Синхронизиран текст","Заглавие, изпълнител, албум и времетраене се изпращат до LRCLIB. Изключването изчиства кеша.","Спектърът използва системния аудиомикс."]),
    ("sr",["Излазни код","Сигнал","Синхронизовани стихови","Наслов, извођач, албум и трајање шаљу се у LRCLIB. Искључивање брише кеш.","Спектар користи системски микс звука."]),
    ("hr",["Izlazni kod","Signal","Sinkronizirani stihovi","Naslov, izvođač, album i trajanje šalju se u LRCLIB. Isključivanje briše predmemoriju.","Spektar koristi zvučni miks sustava."]),
    ("az",["Çıxış","Siqnal","Sinxron mahnı sözləri","Başlıq, ifaçı, albom və müddət LRCLIB-ə göndərilir. Söndürəndə keş silinir.","Spektr sistemin səs qarışığından istifadə edir."]),
    ("kk",["Шығу коды","Сигнал","Синхронды ән мәтіні","Атауы, орындаушысы, альбомы және ұзақтығы LRCLIB қызметіне жіберіледі. Өшіргенде кэш тазаланады.","Спектр жүйенің аралас дыбысын пайдаланады."]),
    ("uz",["Chiqish kodi","Signal","Sinxron qo‘shiq matni","Nom, ijrochi, albom va davomiylik LRCLIB xizmatiga yuboriladi. O‘chirilganda kesh tozalanadi.","Spektr tizimning aralash ovozidan foydalanadi."]),
    ("ar",["رمز الخروج","إشارة","كلمات متزامنة","يُرسل العنوان والفنان والألبوم والمدة إلى LRCLIB. يؤدي الإيقاف إلى مسح ذاكرة التخزين المؤقت.","يستخدم الطيف مزيج صوت النظام."]),
    ("fa",["کد خروج","سیگنال","متن همگام ترانه","عنوان، هنرمند، آلبوم و مدت به LRCLIB فرستاده می‌شوند. با خاموش کردن، حافظهٔ پنهان پاک می‌شود.","طیف از ترکیب صدای سیستم استفاده می‌کند."]),
    ("he",["קוד יציאה","אות","מילות שיר מסונכרנות","שם השיר, האמן, האלבום והמשך נשלחים אל LRCLIB. הכיבוי מנקה את המטמון.","הספקטרום משתמש בתמהיל השמע של המערכת."]),
    ("hi",["निकास कोड","सिग्नल","समयबद्ध गीत के बोल","शीर्षक, कलाकार, एल्बम और अवधि LRCLIB को भेजे जाते हैं। बंद करने से कैश मिट जाता है।","स्पेक्ट्रम सिस्टम के मिश्रित ऑडियो का उपयोग करता है।"]),
    ("bn",["প্রস্থান কোড","সংকেত","সময়ের সাথে গানের কথা","শিরোনাম, শিল্পী, অ্যালবাম ও সময়কাল LRCLIB-এ পাঠানো হয়। বন্ধ করলে ক্যাশ মুছে যায়।","স্পেকট্রাম সিস্টেমের মিশ্র অডিও ব্যবহার করে।"]),
    ("ur",["اخراج کوڈ","سگنل","ہم وقت بول","عنوان، فنکار، البم اور دورانیہ LRCLIB کو بھیجے جاتے ہیں۔ بند کرنے سے کیش صاف ہوتا ہے۔","اسپیکٹرم سسٹم کی ملی جلی آواز استعمال کرتا ہے۔"]),
    ("id",["Kode keluar","Sinyal","Lirik tersinkron","Judul, artis, album, dan durasi dikirim ke LRCLIB. Menonaktifkan akan menghapus cache.","Spektrum memakai campuran audio sistem."]),
    ("ms",["Kod keluar","Isyarat","Lirik segerak","Tajuk, artis, album dan tempoh dihantar ke LRCLIB. Mematikan ciri ini mengosongkan cache.","Spektrum menggunakan campuran audio sistem."]),
    ("vi",["Mã thoát","Tín hiệu","Lời bài hát đồng bộ","Tên bài hát, nghệ sĩ, album và thời lượng được gửi tới LRCLIB. Tắt để xóa bộ nhớ đệm.","Phổ dùng âm thanh trộn của hệ thống."]),
    ("th",["รหัสออก","สัญญาณ","เนื้อเพลงตามเวลา","ส่งชื่อเพลง ศิลปิน อัลบั้ม และความยาวไปยัง LRCLIB การปิดจะล้างแคช","สเปกตรัมใช้เสียงผสมของระบบ"]),
    ("ko",["종료 코드","신호","동기화된 가사","제목, 아티스트, 앨범, 재생 시간을 LRCLIB에 전송합니다. 끄면 캐시가 지워집니다.","스펙트럼은 시스템 오디오 믹스를 사용합니다."]),
    ("ja",["終了コード","シグナル","同期歌詞","曲名、アーティスト、アルバム、再生時間を LRCLIB に送信します。オフにするとキャッシュを消去します。","スペクトラムはシステムの音声ミックスを使用します。"]),
    ("zh_CN",["退出码","信号","同步歌词","将标题、艺人、专辑和时长发送到 LRCLIB。关闭后清空缓存。","频谱使用系统混合音频。"]),
    ("zh_TW",["結束代碼","訊號","同步歌詞","將標題、藝人、專輯與時長傳送給 LRCLIB。關閉後會清除快取。","頻譜使用系統混合音訊。"]),
];
pub(super) fn insert(out: &mut BTreeMap<String, String>, code: &str) {
    let (_, values) = PACKS.iter().find(|p| p.0 == code).unwrap_or(&PACKS[1]);
    for (key, value) in KEYS.into_iter().zip(values) {
        out.insert(key.into(), (*value).into());
    }
}

#[test]
fn media_tools_cover_all_locales() {
    for &(lang, _) in super::LANGUAGES {
        assert_eq!(
            PACKS
                .iter()
                .filter(|p| p.0 == lang
                    && p.1.iter().all(|s| !s.is_empty())
                    && p.1[3].contains("LRCLIB"))
                .count(),
            1
        );
    }
}
