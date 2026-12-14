//! Diller: ekranda gorunen her yazi burada 8 dilde durur. Anahtar Turkce yazidir; `m("Müzik")`
//! secili dildeki karsiligini verir, bulamazsa Turkcesini. Ayni Turkce yazi iki farkli anlamda
//! kullaniliyorsa anahtara `#` ile bir ek konur ("Çıkış#ses"); Turkce gosterilirken ek atilir.
//! Yer tutucular `{ad}` gibi yazilir ve `f()` ile doldurulur.
//! Yeni dil eklemek: DILLER'e ekle, her satira bir sutun ekle, AYLAR / GUNLER / KISA_GUNLER'e ekle.

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// (kod, kendi dilindeki adi). Sira tablodaki sutun sirasidir.
pub const DILLER: [(&str, &str); 8] = [
    ("tr", "Türkçe"),
    ("en", "English"),
    ("zh", "中文"),
    ("hi", "हिन्दी"),
    ("es", "Español"),
    ("ar", "العربية"),
    ("fr", "Français"),
    ("bn", "বাংলা"),
];

static SECILI: AtomicUsize = AtomicUsize::new(0);

/// Ayar: "" = sistem dili, yoksa dil kodu ("en" gibi).
pub fn ayarla(kod: &str) {
    let k = if kod.is_empty() { sistem_dili() } else { kod.to_string() };
    let i = DILLER.iter().position(|d| d.0 == k).unwrap_or(1);
    SECILI.store(i, Ordering::Relaxed);
}

/// Ondalik ayraci: Turkce, Ispanyolca, Fransizca virgul; digerleri nokta.
pub fn ondalik(s: String) -> String {
    if matches!(DILLER[su_an()].0, "tr" | "es" | "fr") { s.replace('.', ",") } else { s }
}

pub fn su_an() -> usize {
    SECILI.load(Ordering::Relaxed)
}

/// Windows'un arayuz dili (or. "tr-TR" -> "tr"); listede yoksa Ingilizce.
fn sistem_dili() -> String {
    let mut tampon = [0u16; 85];
    let n = unsafe { windows::Win32::Globalization::GetUserDefaultLocaleName(&mut tampon) };
    let ad = String::from_utf16_lossy(&tampon[..(n.max(1) - 1) as usize]);
    let kod = ad.split('-').next().unwrap_or("").to_lowercase();
    if DILLER.iter().any(|d| d.0 == kod) { kod } else { "en".into() }
}

fn tablo() -> &'static HashMap<&'static str, &'static [&'static str; 8]> {
    static T: OnceLock<HashMap<&'static str, &'static [&'static str; 8]>> = OnceLock::new();
    T.get_or_init(|| YAZILAR.iter().map(|s| (s[0], s)).collect())
}

/// Turkce anahtarin secili dildeki karsiligi.
pub fn m(anahtar: &'static str) -> &'static str {
    let i = su_an();
    let tr = anahtar.split('#').next().unwrap_or(anahtar);
    match tablo().get(anahtar) {
        Some(s) if i > 0 => s[i],
        _ => tr,
    }
}

/// Yer tutuculu yazi: f("{ad} bağlandı", &[("ad", "Razer")]).
pub fn f(anahtar: &'static str, degerler: &[(&str, &str)]) -> String {
    let mut s = m(anahtar).to_string();
    for (k, v) in degerler {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

/// Yuzde yazimi dile gore: Turkce "%40", Fransizca "40 %", digerleri "40%".
pub fn yuzde(n: impl std::fmt::Display) -> String {
    match DILLER[su_an()].0 {
        "tr" => format!("%{n}"),
        "fr" => format!("{n} %"),
        _ => format!("{n}%"),
    }
}

pub fn ay_adi(ay: u32) -> &'static str {
    AYLAR[su_an()][(ay.clamp(1, 12) - 1) as usize]
}

/// 0 = Pazar
pub fn gun_adi(g: u32) -> &'static str {
    GUNLER[su_an()][(g % 7) as usize]
}

/// Takvim basligi, Pazartesi'den baslar.
pub fn kisa_gunler() -> &'static [&'static str; 7] {
    &KISA_GUNLER[su_an()]
}

const AYLAR: [[&str; 12]; 8] = [
    ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"],
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
    ["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
    ["जनवरी", "फ़रवरी", "मार्च", "अप्रैल", "मई", "जून", "जुलाई", "अगस्त", "सितंबर", "अक्टूबर", "नवंबर", "दिसंबर"],
    ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"],
    ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"],
    ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"],
    ["জানুয়ারি", "ফেব্রুয়ারি", "মার্চ", "এপ্রিল", "মে", "জুন", "জুলাই", "আগস্ট", "সেপ্টেম্বর", "অক্টোবর", "নভেম্বর", "ডিসেম্বর"],
];

const GUNLER: [[&str; 7]; 8] = [
    ["Pazar", "Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi"],
    ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
    ["星期日", "星期一", "星期二", "星期三", "星期四", "星期五", "星期六"],
    ["रविवार", "सोमवार", "मंगलवार", "बुधवार", "गुरुवार", "शुक्रवार", "शनिवार"],
    ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"],
    ["الأحد", "الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت"],
    ["dimanche", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi"],
    ["রবিবার", "সোমবার", "মঙ্গলবার", "বুধবার", "বৃহস্পতিবার", "শুক্রবার", "শনিবার"],
];

const KISA_GUNLER: [[&str; 7]; 8] = [
    ["Pt", "Sa", "Ça", "Pe", "Cu", "Ct", "Pz"],
    ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
    ["一", "二", "三", "四", "五", "六", "日"],
    ["सो", "मं", "बु", "गु", "शु", "श", "र"],
    ["lu", "ma", "mi", "ju", "vi", "sá", "do"],
    ["ن", "ث", "ر", "خ", "ج", "س", "ح"],
    ["lu", "ma", "me", "je", "ve", "sa", "di"],
    ["সো", "ম", "বু", "বৃ", "শু", "শ", "র"],
];

/// [Turkce (anahtar), English, 中文, हिन्दी, Español, العربية, Français, বাংলা]
const YAZILAR: &[[&str; 8]] = &[
    // sekmeler
    ["Müzik", "Music", "音乐", "संगीत", "Música", "الموسيقى", "Musique", "সংগীত"],
    ["Ses", "Sound", "声音", "ध्वनि", "Sonido", "الصوت", "Son", "শব্দ"],
    ["Piller", "Batteries", "电池", "बैटरी", "Baterías", "البطاريات", "Batteries", "ব্যাটারি"],
    ["Pano", "Clipboard", "剪贴板", "क्लिपबोर्ड", "Portapapeles", "الحافظة", "Presse-papiers", "ক্লিপবোর্ড"],
    ["Saat ve zamanlayıcı", "Clock & timer", "时钟和计时器", "घड़ी और टाइमर", "Reloj y temporizador", "الساعة والمؤقت", "Horloge et minuteur", "ঘড়ি ও টাইমার"],
    ["Hava durumu", "Weather", "天气", "मौसम", "El tiempo", "الطقس", "Météo", "আবহাওয়া"],
    ["Sistem", "System", "系统", "सिस्टम", "Sistema", "النظام", "Système", "সিস্টেম"],
    ["Parlaklık", "Brightness", "亮度", "चमक", "Brillo", "السطوع", "Luminosité", "উজ্জ্বলতা"],
    ["Hepsi", "All", "全部", "सभी", "Todas", "الكل", "Toutes", "সব"],
    ["Bu monitör izin vermiyor", "This monitor doesn't allow it", "此显示器不支持", "यह मॉनिटर अनुमति नहीं देता", "Este monitor no lo permite", "هذه الشاشة لا تسمح بذلك", "Cet écran ne le permet pas", "এই মনিটর অনুমতি দেয় না"],
    ["Ekranlar okunuyor…", "Reading displays…", "正在读取显示器…", "डिस्प्ले पढ़े जा रहे हैं…", "Leyendo pantallas…", "جارٍ قراءة الشاشات…", "Lecture des écrans…", "ডিসপ্লে পড়া হচ্ছে…"],
    // bildirimler
    ["{ad} bağlandı", "{ad} connected", "{ad} 已连接", "{ad} कनेक्ट हुआ", "{ad} conectado", "تم توصيل {ad}", "{ad} connecté", "{ad} সংযুক্ত হয়েছে"],
    ["{ad} şarj oluyor", "{ad} is charging", "{ad} 正在充电", "{ad} चार्ज हो रहा है", "{ad} se está cargando", "{ad} قيد الشحن", "{ad} en charge", "{ad} চার্জ হচ্ছে"],
    ["{ad} doldu", "{ad} fully charged", "{ad} 已充满", "{ad} पूरी तरह चार्ज", "{ad} cargado", "{ad} مشحون بالكامل", "{ad} chargé", "{ad} পুরো চার্জ হয়েছে"],
    ["{ad} pili azaldı", "{ad} battery low", "{ad} 电量低", "{ad} की बैटरी कम है", "Batería baja: {ad}", "بطارية {ad} منخفضة", "Batterie faible : {ad}", "{ad}-এর ব্যাটারি কম"],
    ["{ad} pili bitmek üzere", "{ad} battery almost empty", "{ad} 电量即将耗尽", "{ad} की बैटरी लगभग खत्म", "Batería casi agotada: {ad}", "بطارية {ad} على وشك النفاد", "Batterie presque vide : {ad}", "{ad}-এর ব্যাটারি প্রায় শেষ"],
    ["Maç bitti: {ad} şarja tak", "Game over: charge {ad}", "游戏结束：给 {ad} 充电", "मैच खत्म: {ad} चार्ज करें", "Partida terminada: carga {ad}", "انتهت المباراة: اشحن {ad}", "Partie terminée : rechargez {ad}", "ম্যাচ শেষ: {ad} চার্জ দিন"],
    ["Pil uyarılarında ses çal", "Play a sound for battery alerts", "电池提醒时播放声音", "बैटरी अलर्ट पर आवाज़ चलाएँ", "Reproducir un sonido en avisos de batería", "تشغيل صوت لتنبيهات البطارية", "Jouer un son pour les alertes de batterie", "ব্যাটারি সতর্কতায় শব্দ বাজান"],
    ["Süre dolunca ses çal", "Play a sound when the timer ends", "计时结束时播放声音", "टाइमर खत्म होने पर आवाज़ चलाएँ", "Reproducir un sonido al terminar el temporizador", "تشغيل صوت عند انتهاء المؤقت", "Jouer un son à la fin du minuteur", "টাইমার শেষ হলে শব্দ বাজান"],
    ["Süre doldu", "Time's up", "时间到", "समय समाप्त", "Se acabó el tiempo", "انتهى الوقت", "Temps écoulé", "সময় শেষ"],
    // gorunus
    ["Zemin", "Background", "背景", "पृष्ठभूमि", "Fondo", "الخلفية", "Fond", "পটভূমি"],
    ["Yazı", "Text", "文字", "टेक्स्ट", "Texto", "النص", "Texte", "লেখা"],
    ["Vurgu (kapaktan)", "Accent (from cover)", "强调色（取自封面）", "एक्सेंट (कवर से)", "Acento (de la portada)", "لون التمييز (من الغلاف)", "Accent (de la pochette)", "অ্যাকসেন্ট (কভার থেকে)"],
    ["Vurgu", "Accent", "强调色", "एक्सेंट", "Acento", "لون التمييز", "Accent", "অ্যাকসেন্ট"],
    ["Saydamlık", "Opacity", "不透明度", "अपारदर्शिता", "Opacidad", "العتامة", "Opacité", "অস্বচ্ছতা"],
    ["Kapaktan al", "From cover", "取自封面", "कवर से लें", "De la portada", "من الغلاف", "De la pochette", "কভার থেকে নিন"],
    ["opak", "opaque", "不透明", "अपारदर्शी", "opaco", "معتم", "opaque", "অস্বচ্ছ"],
    // muzik, ses
    ["Müzik çalmıyor", "Nothing playing", "未在播放", "कुछ नहीं चल रहा", "No se reproduce nada", "لا يتم تشغيل شيء", "Aucune lecture", "কিছু বাজছে না"],
    ["sessiz", "muted", "静音", "म्यूट", "silencio", "صامت", "muet", "নিঃশব্দ"],
    ["Mikrofon kapalı", "Microphone off", "麦克风已关闭", "माइक्रोफ़ोन बंद", "Micrófono apagado", "الميكروفون مغلق", "Micro coupé", "মাইক্রোফোন বন্ধ"],
    ["Mikrofon açık", "Microphone on", "麦克风已打开", "माइक्रोफ़ोन चालू", "Micrófono encendido", "الميكروفون مفتوح", "Micro activé", "মাইক্রোফোন চালু"],
    ["Mikrofon yok", "No microphone", "无麦克风", "कोई माइक्रोफ़ोन नहीं", "Sin micrófono", "لا يوجد ميكروفون", "Aucun micro", "মাইক্রোফোন নেই"],
    ["Çıkış#ses", "Output", "输出", "आउटपुट", "Salida", "الإخراج", "Sortie", "আউটপুট"],
    // piller
    ["Bağlı cihaz yok", "No devices connected", "未连接设备", "कोई डिवाइस कनेक्ट नहीं", "No hay dispositivos conectados", "لا توجد أجهزة متصلة", "Aucun appareil connecté", "কোনো ডিভাইস সংযুক্ত নেই"],
    ["kapalı (son {s})", "off (last {s})", "已关闭（上次 {s}）", "बंद (पिछली बार {s})", "apagado (último {s})", "مغلق (آخر {s})", "éteint (dernier {s})", "বন্ধ (শেষ {s})"],
    ["kapalı", "off", "已关闭", "बंद", "apagado", "مغلق", "éteint", "বন্ধ"],
    // pano
    ["Son kopyalananlar", "Recently copied", "最近复制", "हाल में कॉपी किए गए", "Copiado recientemente", "المنسوخ مؤخرًا", "Copiés récemment", "সম্প্রতি কপি করা"],
    ["Kopyaladığın yazılar burada görünür", "Text you copy shows up here", "你复制的文字会显示在这里", "आप जो कॉपी करते हैं वह यहाँ दिखेगा", "El texto que copies aparece aquí", "يظهر النص الذي تنسخه هنا", "Les textes copiés apparaissent ici", "আপনি যা কপি করবেন তা এখানে দেখাবে"],
    ["tekerlekle kaydır · {n} tane daha", "scroll with the wheel · {n} more", "滚动滚轮 · 还有 {n} 条", "व्हील से स्क्रॉल करें · {n} और", "desplaza con la rueda · {n} más", "مرّر بالعجلة · {n} أخرى", "faites défiler · {n} de plus", "চাকা দিয়ে স্ক্রল করুন · আরও {n}টি"],
    ["Panoda ara…", "Search clipboard…", "搜索剪贴板…", "क्लिपबोर्ड में खोजें…", "Buscar en el portapapeles…", "ابحث في الحافظة…", "Rechercher dans le presse-papiers…", "ক্লিপবোর্ডে খুঁজুন…"],
    ["Sonuç yok", "No results", "没有结果", "कोई परिणाम नहीं", "Sin resultados", "لا نتائج", "Aucun résultat", "কোনো ফলাফল নেই"],
    ["sabit", "pinned", "已固定", "पिन किया", "fijado", "مثبت", "épinglé", "পিন করা"],
    ["Kopyalandı", "Copied", "已复制", "कॉपी हो गया", "Copiado", "تم النسخ", "Copié", "কপি হয়েছে"],
    ["oturum", "session", "本次会话", "सत्र", "sesión", "الجلسة", "session", "সেশন"],
    ["şimdi", "now", "刚刚", "अभी", "ahora", "الآن", "maintenant", "এখন"],
    ["{n} dk", "{n} min", "{n} 分钟", "{n} मिनट", "{n} min", "{n} د", "{n} min", "{n} মিনিট"],
    ["{n} sa", "{n} h", "{n} 小时", "{n} घं", "{n} h", "{n} س", "{n} h", "{n} ঘণ্টা"],
    ["{n} gün", "{n} d", "{n} 天", "{n} दिन", "{n} d", "{n} ي", "{n} j", "{n} দিন"],
    // saat
    ["Zamanlayıcı", "Timer", "计时器", "टाइमर", "Temporizador", "المؤقت", "Minuteur", "টাইমার"],
    ["Kronometre", "Stopwatch", "秒表", "स्टॉपवॉच", "Cronómetro", "ساعة الإيقاف", "Chronomètre", "স্টপওয়াচ"],
    ["Saat", "Clock", "时钟", "घड़ी", "Reloj", "الساعة", "Horloge", "ঘড়ি"],
    // hava
    ["Hava bilgisi alınıyor…", "Getting weather…", "正在获取天气…", "मौसम लाया जा रहा है…", "Obteniendo el tiempo…", "جارٍ جلب الطقس…", "Récupération de la météo…", "আবহাওয়া আনা হচ্ছে…"],
    ["Şehir seçmek için tıkla", "Click to choose a city", "点击选择城市", "शहर चुनने के लिए क्लिक करें", "Haz clic para elegir una ciudad", "انقر لاختيار مدينة", "Cliquez pour choisir une ville", "শহর বেছে নিতে ক্লিক করুন"],
    ["Hissedilen {h}° · Nem {n} · Rüzgâr {r} km/sa", "Feels like {h}° · Humidity {n} · Wind {r} km/h", "体感 {h}° · 湿度 {n} · 风速 {r} 公里/时", "महसूस {h}° · नमी {n} · हवा {r} किमी/घं", "Sensación {h}° · Humedad {n} · Viento {r} km/h", "الإحساس {h}° · الرطوبة {n} · الرياح {r} كم/س", "Ressenti {h}° · Humidité {n} · Vent {r} km/h", "অনুভূত {h}° · আর্দ্রতা {n} · বাতাস {r} কিমি/ঘ"],
    ["Şehir ara…", "Search for a city…", "搜索城市…", "शहर खोजें…", "Buscar una ciudad…", "ابحث عن مدينة…", "Rechercher une ville…", "শহর খুঁজুন…"],
    ["Şimdi", "Now", "现在", "अभी", "Ahora", "الآن", "Maintenant", "এখন"],
    ["Ses değişince göster", "Show when volume changes", "音量变化时显示", "आवाज़ बदलने पर दिखाएँ", "Mostrar al cambiar el volumen", "إظهار عند تغيير الصوت", "Afficher quand le volume change", "ভলিউম বদলালে দেখান"],
    ["Caps / Num Lock göster", "Show Caps / Num Lock", "显示 Caps / Num Lock", "Caps / Num Lock दिखाएँ", "Mostrar Bloq Mayús / Num", "إظهار Caps / Num Lock", "Afficher Verr. Maj / Num", "Caps / Num Lock দেখান"],
    ["Ağ", "Network", "网络", "नेटवर्क", "Red", "الشبكة", "Réseau", "নেটওয়ার্ক"],
    ["Bağlantı yok", "No connection", "无连接", "कनेक्शन नहीं", "Sin conexión", "لا يوجد اتصال", "Pas de connexion", "সংযোগ নেই"],
    ["İnternet koptu", "Internet disconnected", "网络已断开", "इंटरनेट बंद हो गया", "Internet desconectado", "انقطع الإنترنت", "Internet coupé", "ইন্টারনেট বিচ্ছিন্ন"],
    ["İnternet geri geldi", "Internet is back", "网络已恢复", "इंटरनेट वापस आया", "Internet de vuelta", "عاد الإنترنت", "Internet rétabli", "ইন্টারনেট ফিরেছে"],
    ["İnternet kopunca / gelince haber ver", "Notify when internet drops / returns", "网络断开/恢复时通知", "इंटरनेट जाने/आने पर बताएँ", "Avisar si Internet se corta / vuelve", "إشعار عند انقطاع/عودة الإنترنت", "Prévenir si Internet coupe / revient", "ইন্টারনেট গেলে/এলে জানান"],
    ["{n} sn", "{n} s", "{n} 秒", "{n} से", "{n} s", "{n} ث", "{n} s", "{n} সে"],
    ["Sıcaklık Fahrenhayt (°F) olsun", "Temperature in Fahrenheit (°F)", "温度使用华氏度 (°F)", "तापमान फ़ारेनहाइट (°F) में", "Temperatura en Fahrenheit (°F)", "درجة الحرارة بالفهرنهايت (°F)", "Température en Fahrenheit (°F)", "তাপমাত্রা ফারেনহাইটে (°F)"],
    ["Rüzgâr mil/saat (mph) olsun", "Wind in miles per hour (mph)", "风速使用英里/小时 (mph)", "हवा मील/घंटा (mph) में", "Viento en millas por hora (mph)", "الرياح بالميل/ساعة (mph)", "Vent en miles par heure (mph)", "বাতাস মাইল/ঘণ্টায় (mph)"],
    ["12 saatlik gösterim (AM/PM)", "12-hour clock (AM/PM)", "12 小时制 (AM/PM)", "12 घंटे की घड़ी (AM/PM)", "Reloj de 12 horas (AM/PM)", "نظام 12 ساعة (AM/PM)", "Horloge 12 heures (AM/PM)", "১২ ঘণ্টার ঘড়ি (AM/PM)"],
    ["Otomatik: saat aralığı", "Auto: time range", "自动:按时间段", "ऑटो: समय सीमा", "Auto: franja horaria", "تلقائي: نطاق زمني", "Auto : plage horaire", "স্বয়ংক্রিয়: সময়সীমা"],
    ["Otomatik: konuma göre", "Auto: by location", "自动:按位置", "ऑटो: स्थान के अनुसार", "Auto: según ubicación", "تلقائي: حسب الموقع", "Auto : selon la position", "স্বয়ংক্রিয়: অবস্থান অনুযায়ী"],
    ["Otomatik: 21:00–07:00", "Auto: 21:00–07:00", "自动:21:00–07:00", "ऑटो: 21:00–07:00", "Auto: 21:00–07:00", "تلقائي: 21:00–07:00", "Auto : 21:00–07:00", "স্বয়ংক্রিয়: 21:00–07:00"],
    ["Otomatik: kapalı", "Auto: off", "自动:关", "ऑटो: बंद", "Auto: desactivado", "تلقائي: إيقاف", "Auto : désactivé", "স্বয়ংক্রিয়: বন্ধ"],
    ["Geçmişi kendiliğinden sil", "Auto-clear history", "自动清除历史", "इतिहास अपने-आप मिटाएँ", "Borrar historial solo", "مسح السجل تلقائيًا", "Effacer l'historique", "ইতিহাস নিজে মুছুন"],
    ["Konuma göre aç (gün batımı – gün doğumu)", "On by location (sunset – sunrise)", "按位置开启(日落至日出)", "स्थान के अनुसार चालू (सूर्यास्त–सूर्योदय)", "Según ubicación (atardecer – amanecer)", "حسب الموقع (الغروب – الشروق)", "Selon la position (coucher – lever du soleil)", "অবস্থান অনুযায়ী চালু (সূর্যাস্ত – সূর্যোদয়)"],
    ["Silme süresi", "Clear after", "清除时间", "मिटाने का समय", "Borrar tras", "مدة المسح", "Effacer après", "মোছার সময়"],
    ["Rahatsız etme (bildirimleri sustur)", "Do not disturb (silence notifications)", "勿扰模式(静音通知)", "परेशान न करें (सूचनाएँ बंद)", "No molestar (silenciar avisos)", "عدم الإزعاج (كتم الإشعارات)", "Ne pas déranger (couper les notifications)", "বিরক্ত করবেন না (বিজ্ঞপ্তি বন্ধ)"],
    ["Rahatsız etme", "Do not disturb", "勿扰模式", "परेशान न करें", "No molestar", "عدم الإزعاج", "Ne pas déranger", "বিরক্ত করবেন না"],
    ["Windows temasını izle", "Follow Windows theme", "跟随 Windows 主题", "Windows थीम का पालन करें", "Seguir el tema de Windows", "اتباع سمة Windows", "Suivre le thème Windows", "Windows থিম অনুসরণ করুন"],
    ["Boyut", "Size", "大小", "आकार", "Tamaño", "الحجم", "Taille", "আকার"],
    ["Mavi ışık otomatiği", "Blue light schedule", "蓝光自动计划", "ब्लू लाइट शेड्यूल", "Luz azul automática", "جدولة الضوء الأزرق", "Lumière bleue automatique", "ব্লু লাইট সময়সূচি"],
    ["Geçmişi kendiliğinden silme", "Don't auto-clear history", "不自动清除历史", "इतिहास अपने-आप न मिटाएँ", "No borrar el historial solo", "عدم مسح السجل تلقائيًا", "Ne pas effacer l'historique", "ইতিহাস নিজে মুছবে না"],
    ["10 dakika sonra sil", "Clear after 10 minutes", "10 分钟后清除", "10 मिनट बाद मिटाएँ", "Borrar tras 10 minutos", "المسح بعد 10 دقائق", "Effacer après 10 minutes", "১০ মিনিট পরে মুছুন"],
    ["1 saat sonra sil", "Clear after 1 hour", "1 小时后清除", "1 घंटे बाद मिटाएँ", "Borrar tras 1 hora", "المسح بعد ساعة", "Effacer après 1 heure", "১ ঘণ্টা পরে মুছুন"],
    ["8 saat sonra sil", "Clear after 8 hours", "8 小时后清除", "8 घंटे बाद मिटाएँ", "Borrar tras 8 horas", "المسح بعد 8 ساعات", "Effacer après 8 heures", "৮ ঘণ্টা পরে মুছুন"],
    ["Pil desteği iste (bilgi dosyası)", "Request battery support (info file)", "请求电池支持（信息文件）", "बैटरी सहायता का अनुरोध (जानकारी फ़ाइल)", "Pedir soporte de batería (archivo de información)", "طلب دعم البطارية (ملف معلومات)", "Demander la prise en charge de la batterie (fichier d'infos)", "ব্যাটারি সহায়তা চান (তথ্য ফাইল)"],
    ["Destek dosyası hazır", "Support file ready", "支持文件已就绪", "सहायता फ़ाइल तैयार है", "Archivo de soporte listo", "ملف الدعم جاهز", "Fichier d'assistance prêt", "সহায়তা ফাইল প্রস্তুত"],
    ["Cihaz listesi yazılamadı", "Could not save device list", "无法保存设备列表", "डिवाइस सूची नहीं सहेजी जा सकी", "No se pudo guardar la lista", "تعذر حفظ قائمة الأجهزة", "Impossible d'enregistrer la liste", "ডিভাইস তালিকা সংরক্ষণ করা যায়নি"],
    ["{n} cihaz · nimbo-destek.txt dosyasını gönder", "{n} devices · send nimbo-destek.txt", "{n} 台设备 · 发送 nimbo-destek.txt", "{n} डिवाइस · nimbo-destek.txt भेजें", "{n} dispositivos · envía nimbo-destek.txt", "{n} جهاز · أرسل nimbo-destek.txt", "{n} appareils · envoyez nimbo-destek.txt", "{n}টি ডিভাইস · nimbo-destek.txt পাঠান"],
    ["Saniyeyi göster", "Show seconds", "显示秒", "सेकंड दिखाएँ", "Mostrar segundos", "إظهار الثواني", "Afficher les secondes", "সেকেন্ড দেখান"],
    ["Pomodoro · {f} {n}/{t}", "Pomodoro · {f} {n}/{t}", "番茄钟 · {f} {n}/{t}", "पोमोडोरो · {f} {n}/{t}", "Pomodoro · {f} {n}/{t}", "بومودورو · {f} {n}/{t}", "Pomodoro · {f} {n}/{t}", "পোমোডোরো · {f} {n}/{t}"],
    ["Çalışma", "Focus", "专注", "काम", "Trabajo", "تركيز", "Travail", "কাজ"],
    ["Mola", "Break", "休息", "विराम", "Descanso", "استراحة", "Pause", "বিরতি"],
    ["Uzun mola", "Long break", "长休息", "लंबा विराम", "Descanso largo", "استراحة طويلة", "Longue pause", "দীর্ঘ বিরতি"],
    ["Çalışma zamanı", "Time to focus", "开始专注", "काम का समय", "A trabajar", "وقت التركيز", "Au travail", "কাজের সময়"],
    ["Mola zamanı", "Break time", "休息时间", "विराम का समय", "Hora de descansar", "وقت الاستراحة", "C'est la pause", "বিরতির সময়"],
    ["Mavi ışık filtresi", "Blue light filter", "蓝光过滤", "नीली रोशनी फ़िल्टर", "Filtro de luz azul", "مرشح الضوء الأزرق", "Filtre lumière bleue", "নীল আলো ফিল্টার"],
    ["Mavi ışık filtresi ›", "Blue light filter ›", "蓝光过滤 ›", "नीली रोशनी फ़िल्टर ›", "Filtro de luz azul ›", "مرشح الضوء الأزرق ›", "Filtre lumière bleue ›", "নীল আলো ফিল্টার ›"],
    ["‹ Parlaklık", "‹ Brightness", "‹ 亮度", "‹ चमक", "‹ Brillo", "‹ السطوع", "‹ Luminosité", "‹ উজ্জ্বলতা"],
    ["Nimbo {v} çıktı", "Nimbo {v} is out", "Nimbo {v} 已发布", "Nimbo {v} आ गया", "Nimbo {v} ya está disponible", "صدر Nimbo {v}", "Nimbo {v} est disponible", "Nimbo {v} এসেছে"],
    ["Nimbo'nun yeni sürümünü haber ver", "Notify me of new Nimbo versions", "有新版本时通知我", "नए Nimbo संस्करण की सूचना दें", "Avisar de nuevas versiones de Nimbo", "أبلغني بالإصدارات الجديدة من Nimbo", "Prévenir des nouvelles versions de Nimbo", "নতুন Nimbo সংস্করণের খবর দিন"],
    ["Pomodoro çalışma (dk)", "Pomodoro focus (min)", "番茄钟专注 (分)", "पोमोडोरो काम (मिनट)", "Pomodoro trabajo (min)", "تركيز بومودورو (د)", "Pomodoro travail (min)", "পোমোডোরো কাজ (মিনিট)"],
    ["Pomodoro mola (dk)", "Pomodoro break (min)", "番茄钟休息 (分)", "पोमोडोरो विराम (मिनट)", "Pomodoro descanso (min)", "استراحة بومودورو (د)", "Pomodoro pause (min)", "পোমোডোরো বিরতি (মিনিট)"],
    ["Pomodoro uzun mola (dk)", "Pomodoro long break (min)", "番茄钟长休息 (分)", "पोमोडोरो लंबा विराम (मिनट)", "Pomodoro descanso largo (min)", "استراحة بومودورو الطويلة (د)", "Pomodoro longue pause (min)", "পোমোডোরো দীর্ঘ বিরতি (মিনিট)"],
    ["Pomodoro tur sayısı", "Pomodoro rounds", "番茄钟轮数", "पोमोडोरो राउंड", "Rondas de Pomodoro", "جولات بومودورو", "Tours Pomodoro", "পোমোডোরো রাউন্ড"],
    ["Sıcaklık", "Temperature", "温度", "तापमान", "Temperatura", "الحرارة", "Température", "তাপমাত্রা"],
    ["Rüzgâr hızı", "Wind speed", "风速", "हवा की गति", "Velocidad del viento", "سرعة الرياح", "Vitesse du vent", "বাতাসের গতি"],
    ["işlemci", "CPU", "处理器", "सीपीयू", "CPU", "المعالج", "CPU", "সিপিইউ"],
    ["Güncelle · {v}", "Update · {v}", "更新 · {v}", "अपडेट · {v}", "Actualizar · {v}", "تحديث · {v}", "Mettre à jour · {v}", "আপডেট · {v}"],
    ["İndiriliyor…", "Downloading…", "下载中…", "डाउनलोड हो रहा है…", "Descargando…", "جارٍ التنزيل…", "Téléchargement…", "ডাউনলোড হচ্ছে…"],
    ["Güncellenemedi, tekrar dene", "Update failed, retry", "更新失败，请重试", "अपडेट विफल, फिर कोशिश करें", "Error al actualizar, reintenta", "فشل التحديث، أعد المحاولة", "Échec, réessayer", "আপডেট ব্যর্থ, আবার চেষ্টা করুন"],
    ["Yeniden başlıyor…", "Restarting…", "正在重启…", "पुनः आरंभ हो रहा है…", "Reiniciando…", "جارٍ إعادة التشغيل…", "Redémarrage…", "পুনরায় চালু হচ্ছে…"],
    ["Güncellemeleri denetle", "Check for updates", "检查更新", "अपडेट जांचें", "Buscar actualizaciones", "التحقق من التحديثات", "Rechercher des mises à jour", "আপডেট খুঁজুন"],
    ["Denetleniyor…", "Checking…", "检查中…", "जांच हो रही है…", "Comprobando…", "جارٍ التحقق…", "Vérification…", "খোঁজা হচ্ছে…"],
    ["Nimbo güncel", "Nimbo is up to date", "Nimbo 已是最新", "Nimbo अप-टू-डेट है", "Nimbo está al día", "Nimbo محدّث", "Nimbo est à jour", "Nimbo হালনাগাদ আছে"],
    ["Denetlenemedi", "Could not check", "无法检查", "जांच नहीं हो सकी", "No se pudo comprobar", "تعذّر التحقق", "Vérification impossible", "খোঁজা যায়নি"],
    ["Yeni sürüm: {v}", "New version: {v}", "新版本：{v}", "नया संस्करण: {v}", "Nueva versión: {v}", "إصدار جديد: {v}", "Nouvelle version : {v}", "নতুন সংস্করণ: {v}"],
    ["GitHub sayfası", "GitHub page", "GitHub 页面", "GitHub पेज", "Página de GitHub", "صفحة GitHub", "Page GitHub", "GitHub পেজ"],
    ["Dosya rafı", "File shelf", "文件架", "फ़ाइल शेल्फ़", "Estante de archivos", "رف الملفات", "Étagère de fichiers", "ফাইল শেল্ফ"],
    ["Panoda resimler", "Images in clipboard", "剪贴板中的图片", "क्लिपबोर्ड में चित्र", "Imágenes en el portapapeles", "الصور في الحافظة", "Images dans le presse-papiers", "ক্লিপবোর্ডে ছবি"],
    ["Bağlı cihazlar", "Connected devices", "已连接设备", "जुड़े उपकरण", "Dispositivos conectados", "الأجهزة المتصلة", "Appareils connectés", "সংযুক্ত ডিভাইস"],
    ["Taranıyor…", "Scanning…", "正在扫描…", "स्कैन हो रहा है…", "Buscando…", "جارٍ البحث…", "Recherche…", "স্ক্যান হচ্ছে…"],
    ["Cihaz tara", "Scan devices", "扫描设备", "उपकरण स्कैन करें", "Buscar dispositivos", "ابحث عن الأجهزة", "Rechercher des appareils", "ডিভাইস স্ক্যান করুন"],
    ["Cihazlar Bluetooth, USB ve oyun kolu olarak aranır", "Looks for Bluetooth, USB and game controller devices", "搜索蓝牙、USB 和游戏手柄设备", "ब्लूटूथ, USB और गेम कंट्रोलर उपकरण खोजे जाते हैं", "Busca dispositivos Bluetooth, USB y mandos", "يبحث عن أجهزة بلوتوث وUSB ووحدات التحكم", "Recherche les appareils Bluetooth, USB et manettes", "ব্লুটুথ, USB ও গেম কন্ট্রোলার ডিভাইস খোঁজা হয়"],
    ["Bırak, rafa girsin", "Drop to add to the shelf", "松开即可放入架子", "छोड़ें, शेल्फ़ में जुड़ जाएगा", "Suelta para añadir al estante", "أفلت لإضافته إلى الرف", "Relâchez pour l'ajouter à l'étagère", "ছাড়ুন, শেল্ফে যোগ হবে"],
    ["Dosyayı adanın üstüne bırak, sonra istediğin yere sürükle", "Drop a file on the island, then drag it anywhere", "把文件拖到灵动岛上，之后可拖到任意位置", "फ़ाइल को आइलैंड पर छोड़ें, फिर कहीं भी खींचें", "Suelta un archivo en la isla y arrástralo donde quieras", "أفلت ملفًا على الجزيرة ثم اسحبه إلى أي مكان", "Déposez un fichier sur l'île, puis faites-le glisser où vous voulez", "ফাইল আইল্যান্ডে ছাড়ুন, তারপর যেখানে খুশি টেনে নিন"],
    ["Raf · {n}", "Shelf · {n}", "架子 · {n}", "शेल्फ़ · {n}", "Estante · {n}", "الرف · {n}", "Étagère · {n}", "শেল্ফ · {n}"],
    ["Resim {en}×{boy}", "Image {en}×{boy}", "图片 {en}×{boy}", "चित्र {en}×{boy}", "Imagen {en}×{boy}", "صورة {en}×{boy}", "Image {en}×{boy}", "ছবি {en}×{boy}"],
    ["km/sa", "km/h", "km/h", "km/h", "km/h", "كم/س", "km/h", "কিমি/ঘ"],
    ["mph", "mph", "英里/时", "mph", "mph", "ميل/س", "mph", "mph"],
    ["Kamera ışığı", "Camera light", "摄像头指示灯", "कैमरा लाइट", "Luz de cámara", "ضوء الكاميرا", "Témoin caméra", "ক্যামেরা আলো"],
    ["Mikrofon ışığı", "Microphone light", "麦克风指示灯", "माइक्रोफ़ोन लाइट", "Luz de micrófono", "ضوء الميكروفون", "Témoin micro", "মাইক্রোফোন আলো"],
    ["Programa göre ışık", "Light per app", "按应用设置指示灯", "ऐप के अनुसार लाइट", "Luz por aplicación", "الضوء لكل تطبيق", "Témoin par appli", "অ্যাপ অনুযায়ী আলো"],
    ["Kamera ya da mikrofon kullanan program henüz görülmedi", "No app has used the camera or microphone yet", "尚无应用使用摄像头或麦克风", "अभी तक किसी ऐप ने कैमरा या माइक्रोफ़ोन का उपयोग नहीं किया", "Ninguna aplicación ha usado aún la cámara o el micrófono", "لم يستخدم أي تطبيق الكاميرا أو الميكروفون بعد", "Aucune appli n’a encore utilisé la caméra ou le micro", "এখনও কোনো অ্যাপ ক্যামেরা বা মাইক্রোফোন ব্যবহার করেনি"],
    ["Ses çıkaran program yok", "No app is playing sound", "没有应用在播放声音", "कोई ऐप आवाज़ नहीं चला रहा", "Ninguna aplicación reproduce sonido", "لا يوجد تطبيق يشغّل صوتًا", "Aucune appli ne joue de son", "কোনো অ্যাপ শব্দ চালাচ্ছে না"],
    ["AÇIK", "ON", "开", "चालू", "SÍ", "تشغيل", "OUI", "চালু"],
    ["KAPALI", "OFF", "关", "बंद", "NO", "إيقاف", "NON", "বন্ধ"],
    ["Görünüm", "Look", "外观", "रूप", "Aspecto", "المظهر", "Apparence", "চেহারা"],
    ["Genel", "General", "通用", "सामान्य", "General", "عام", "Général", "সাধারণ"],
    ["Müzik kapalı", "Music is off", "音乐已关闭", "संगीत बंद है", "Música desactivada", "الموسيقى متوقفة", "Musique désactivée", "সংগীত বন্ধ"],
    ["Hissedilen {h}° · Nem {n} · Rüzgâr {r} mph", "Feels like {h}° · Humidity {n} · Wind {r} mph", "体感 {h}° · 湿度 {n} · 风速 {r} 英里/时", "महसूस {h}° · नमी {n} · हवा {r} mph", "Sensación {h}° · Humedad {n} · Viento {r} mph", "الإحساس {h}° · الرطوبة {n} · الرياح {r} ميل/س", "Ressenti {h}° · Humidité {n} · Vent {r} mph", "অনুভূত {h}° · আর্দ্রতা {n} · বাতাস {r} mph"],
    ["Konumumu bul", "Find my location", "查找我的位置", "मेरी लोकेशन खोजें", "Buscar mi ubicación", "ابحث عن موقعي", "Trouver ma position", "আমার অবস্থান খুঁজুন"],
    ["Konumum", "My location", "我的位置", "मेरी लोकेशन", "Mi ubicación", "موقعي", "Ma position", "আমার অবস্থান"],
    ["Konum izni kapalı: Windows Ayarlar > Gizlilik > Konum", "Location is off: Windows Settings > Privacy > Location", "位置权限已关闭：Windows 设置 > 隐私 > 位置", "लोकेशन बंद है: Windows सेटिंग्स > गोपनीयता > लोकेशन", "Ubicación desactivada: Configuración > Privacidad > Ubicación", "الموقع متوقف: الإعدادات > الخصوصية > الموقع", "Localisation désactivée : Paramètres > Confidentialité > Localisation", "অবস্থান বন্ধ: Windows সেটিংস > গোপনীয়তা > অবস্থান"],
    ["Konum bulunamadı", "Couldn't find your location", "无法找到位置", "लोकेशन नहीं मिली", "No se encontró la ubicación", "تعذر العثور على الموقع", "Position introuvable", "অবস্থান পাওয়া যায়নি"],
    ["Bugün", "Today", "今天", "आज", "Hoy", "اليوم", "Aujourd’hui", "আজ"],
    ["1 sa", "1 h", "1 时", "1 घं", "1 h", "1 س", "1 h", "১ ঘ"],
    ["4 sa", "4 h", "4 时", "4 घं", "4 h", "4 س", "4 h", "৪ ঘ"],
    ["Gün#hava", "Day", "天", "दिन", "Día", "يوم", "Jour", "দিন"],
    ["Açık", "Clear", "晴", "साफ़", "Despejado", "صافٍ", "Dégagé", "পরিষ্কার"],
    ["Çoğunlukla açık", "Mostly clear", "大部晴朗", "ज़्यादातर साफ़", "Mayormente despejado", "صافٍ في الغالب", "Plutôt dégagé", "বেশিরভাগ পরিষ্কার"],
    ["Parçalı bulutlu", "Partly cloudy", "多云", "आंशिक बादल", "Parcialmente nublado", "غائم جزئيًا", "Partiellement nuageux", "আংশিক মেঘলা"],
    ["Kapalı#hava", "Overcast", "阴", "घने बादल", "Cubierto", "غائم", "Couvert", "মেঘাচ্ছন্ন"],
    ["Sisli", "Foggy", "雾", "कोहरा", "Niebla", "ضباب", "Brouillard", "কুয়াশা"],
    ["Çisenti", "Drizzle", "毛毛雨", "बूंदाबांदी", "Llovizna", "رذاذ", "Bruine", "গুঁড়ি গুঁড়ি বৃষ্টি"],
    ["Yağmurlu", "Rain", "雨", "बारिश", "Lluvia", "مطر", "Pluie", "বৃষ্টি"],
    ["Karlı", "Snow", "雪", "बर्फ़", "Nieve", "ثلج", "Neige", "তুষার"],
    ["Sağanak", "Showers", "阵雨", "बौछारें", "Chubascos", "زخات", "Averses", "ঝরো বৃষ্টি"],
    ["Kar sağanağı", "Snow showers", "阵雪", "बर्फ़ की बौछारें", "Chubascos de nieve", "زخات ثلجية", "Averses de neige", "তুষারঝড়"],
    ["Gök gürültülü", "Thunderstorm", "雷暴", "आंधी-तूफ़ान", "Tormenta", "عاصفة رعدية", "Orage", "বজ্রঝড়"],
    // sistem
    ["İşlemci", "CPU", "处理器", "प्रोसेसर", "Procesador", "المعالج", "Processeur", "প্রসেসর"],
    ["Ekran kartı", "GPU", "显卡", "ग्राफ़िक्स कार्ड", "Tarjeta gráfica", "بطاقة الرسومات", "Carte graphique", "গ্রাফিক্স কার্ড"],
    ["sıcaklık", "temperature", "温度", "तापमान", "temperatura", "الحرارة", "température", "তাপমাত্রা"],
    ["Bellek", "Memory", "内存", "मेमोरी", "Memoria", "الذاكرة", "Mémoire", "মেমরি"],
    ["kullanılan", "used", "已用", "उपयोग में", "en uso", "مستخدمة", "utilisée", "ব্যবহৃত"],
    // sag alt ipuclari
    ["{ad}: {s}, şarj oluyor", "{ad}: {s}, charging", "{ad}：{s}，正在充电", "{ad}: {s}, चार्ज हो रहा है", "{ad}: {s}, cargando", "{ad}: {s}، قيد الشحن", "{ad} : {s}, en charge", "{ad}: {s}, চার্জ হচ্ছে"],
    ["{ad}: kapalı ya da uykuda (son {s})", "{ad}: off or asleep (last {s})", "{ad}：已关闭或休眠（上次 {s}）", "{ad}: बंद या स्लीप में (पिछली बार {s})", "{ad}: apagado o en reposo (último {s})", "{ad}: مغلق أو في وضع السكون (آخر {s})", "{ad} : éteint ou en veille (dernier {s})", "{ad}: বন্ধ বা ঘুমন্ত (শেষ {s})"],
    ["{ad}: kapalı ya da uykuda", "{ad}: off or asleep", "{ad}：已关闭或休眠", "{ad}: बंद या स्लीप में", "{ad}: apagado o en reposo", "{ad}: مغلق أو في وضع السكون", "{ad} : éteint ou en veille", "{ad}: বন্ধ বা ঘুমন্ত"],
    // menu
    ["Ekran", "Display", "显示器", "डिस्प्ले", "Pantalla", "الشاشة", "Écran", "ডিসপ্লে"],
    ["Ekran {n}", "Display {n}", "显示器 {n}", "डिस्प्ले {n}", "Pantalla {n}", "الشاشة {n}", "Écran {n}", "ডিসপ্লে {n}"],
    ["ana", "main", "主", "मुख्य", "principal", "الرئيسية", "principal", "প্রধান"],
    ["Düşük pil sınırı", "Low battery level", "低电量阈值", "कम बैटरी सीमा", "Nivel de batería baja", "حد البطارية المنخفضة", "Seuil de batterie faible", "কম ব্যাটারির সীমা"],
    ["Pil bildirimleri", "Battery notifications", "电池通知", "बैटरी सूचनाएँ", "Avisos de batería", "إشعارات البطارية", "Notifications de batterie", "ব্যাটারি বিজ্ঞপ্তি"],
    ["Şarkı değişince göster", "Show when the song changes", "切歌时显示", "गाना बदलने पर दिखाएँ", "Mostrar al cambiar de canción", "إظهار عند تغيير الأغنية", "Afficher au changement de titre", "গান বদলালে দেখান"],
    ["Boştayken simge", "Icon when idle", "空闲时显示图标", "निष्क्रिय होने पर आइकन", "Icono en reposo", "أيقونة عند الخمول", "Icône au repos", "নিষ্ক্রিয় অবস্থায় আইকন"],
    ["Tıklama alttaki programa geçsin", "Clicks pass through to the app below", "点击穿透到下方程序", "क्लिक नीचे वाले ऐप तक जाएँ", "Los clics pasan a la app de debajo", "تمرير النقرات إلى البرنامج أسفلها", "Les clics passent à l'appli dessous", "ক্লিক নিচের অ্যাপে যাক"],
    ["İnce ışık modu", "Thin light bar mode", "细光条模式", "पतली रोशनी मोड", "Modo línea de luz", "وضع خط الضوء الرفيع", "Mode fine barre lumineuse", "সরু আলো মোড"],
    ["Adayı üst ortaya al", "Move island to top center", "将岛移回顶部中央", "आइलैंड को ऊपर बीच में लाएँ", "Mover la isla arriba al centro", "نقل الجزيرة إلى أعلى الوسط", "Remettre l'île en haut au centre", "আইল্যান্ড উপরে মাঝখানে আনুন"],
    ["Oyunda gizle", "Hide in games", "游戏时隐藏", "गेम में छिपाएँ", "Ocultar en juegos", "إخفاء أثناء اللعب", "Masquer en jeu", "গেমে লুকান"],
    ["Başlangıçta çalış", "Start with Windows", "开机启动", "Windows के साथ शुरू करें", "Iniciar con Windows", "التشغيل مع Windows", "Lancer au démarrage", "Windows-এর সাথে চালু করুন"],
    ["Maç bitince şarj hatırlat", "Remind to charge after a game", "游戏结束后提醒充电", "गेम के बाद चार्ज याद दिलाएँ", "Recordar cargar tras jugar", "تذكير بالشحن بعد اللعب", "Rappel de recharge après une partie", "গেমের পরে চার্জের কথা মনে করান"],
    ["Süre dolunca oyunda da göster", "Show timer alerts in games too", "游戏中也显示计时提醒", "गेम में भी टाइमर अलर्ट दिखाएँ", "Avisos del temporizador también en juegos", "إظهار تنبيه المؤقت أثناء اللعب أيضًا", "Alertes du minuteur aussi en jeu", "গেমেও টাইমারের সতর্কতা দেখান"],
    ["Sekmeler", "Tabs", "标签页", "टैब", "Pestañas", "علامات التبويب", "Onglets", "ট্যাব"],
    ["Kapalı", "Off", "关闭", "बंद", "Desactivado", "إيقاف", "Désactivé", "বন্ধ"],
    ["Adayı göster", "Show the island", "显示灵动岛", "आइलैंड दिखाएँ", "Mostrar la isla", "إظهار الجزيرة", "Afficher l'îlot", "আইল্যান্ড দেখান"],
    ["Pilleri şimdi oku", "Read batteries now", "立即读取电量", "बैटरी अभी पढ़ें", "Leer baterías ahora", "قراءة البطاريات الآن", "Lire les batteries", "এখনই ব্যাটারি পড়ুন"],
    ["Çıkış", "Exit", "退出", "बाहर निकलें", "Salir", "خروج", "Quitter", "প্রস্থান"],
    ["Nimbo'yu kaldır…", "Uninstall Nimbo…", "卸载 Nimbo…", "Nimbo अनइंस्टॉल करें…", "Desinstalar Nimbo…", "إزالة Nimbo…", "Désinstaller Nimbo…", "Nimbo আনইনস্টল করুন…"],
    ["Nimbo'yu kaldır", "Uninstall Nimbo", "卸载 Nimbo", "Nimbo अनइंस्टॉल करें", "Desinstalar Nimbo", "إزالة Nimbo", "Désinstaller Nimbo", "Nimbo আনইনস্টল করুন"],
    ["Windows uygulama listesinde göster", "Show in Windows app list", "在 Windows 应用列表中显示", "Windows ऐप सूची में दिखाएँ", "Mostrar en la lista de apps de Windows", "إظهار في قائمة تطبيقات Windows", "Afficher dans la liste des applications Windows", "Windows অ্যাপ তালিকায় দেখান"],
    ["Nimbo bu bilgisayardan kaldırılacak.", "Nimbo will be removed from this computer.", "将从此电脑中移除 Nimbo。", "Nimbo इस कंप्यूटर से हटा दिया जाएगा।", "Nimbo se eliminará de este equipo.", "ستتم إزالة Nimbo من هذا الكمبيوتر.", "Nimbo sera supprimé de cet ordinateur.", "Nimbo এই কম্পিউটার থেকে সরানো হবে।"],
    ["Ayarlarımı da sil", "Also delete my settings", "同时删除我的设置", "मेरी सेटिंग्स भी हटाएँ", "Eliminar también mis ajustes", "احذف إعداداتي أيضًا", "Supprimer aussi mes réglages", "আমার সেটিংসও মুছুন"],
    ["Kayıtlı ayarların da silinsin, hiçbir iz kalmasın", "Saved settings are removed too, nothing is left behind", "已保存的设置也会被删除，不留任何痕迹", "सहेजी गई सेटिंग्स भी हटेंगी, कुछ भी नहीं बचेगा", "Se borran también los ajustes guardados, sin dejar rastro", "تُحذف الإعدادات المحفوظة أيضًا دون ترك أي أثر", "Les réglages enregistrés sont aussi supprimés, sans laisser de trace", "সংরক্ষিত সেটিংসও মুছে যাবে, কিছুই থাকবে না"],
    ["CPU sıcaklık yardımcısı kurulduysa, onu kaldırmak için Windows bir kez izin isteyecek.", "If the CPU temperature helper is installed, Windows will ask for permission once to remove it.", "如果安装了 CPU 温度助手，Windows 会请求一次权限来移除它。", "यदि CPU तापमान सहायक इंस्टॉल है, तो उसे हटाने के लिए Windows एक बार अनुमति माँगेगा।", "Si el ayudante de temperatura de la CPU está instalado, Windows pedirá permiso una vez para eliminarlo.", "إذا كان مساعد حرارة المعالج مثبتًا، فسيطلب Windows إذنًا مرة واحدة لإزالته.", "Si l'assistant de température du processeur est installé, Windows demandera une fois l'autorisation de le supprimer.", "CPU তাপমাত্রা সহায়ক ইনস্টল থাকলে, সেটি সরাতে Windows একবার অনুমতি চাইবে।"],
    ["Vazgeç", "Cancel", "取消", "रद्द करें", "Cancelar", "إلغاء", "Annuler", "বাতিল"],
    ["Kaldır", "Uninstall", "卸载", "हटाएँ", "Desinstalar", "إزالة", "Désinstaller", "আনইনস্টল"],
    ["Masaüstünde kısayol", "Desktop shortcut", "桌面快捷方式", "डेस्कटॉप शॉर्टकट", "Acceso directo en el escritorio", "اختصار على سطح المكتب", "Raccourci sur le bureau", "ডেস্কটপ শর্টকাট"],
    ["Nimbo kısayolu", "Nimbo shortcut", "Nimbo 快捷方式", "Nimbo शॉर्टकट", "Acceso directo de Nimbo", "اختصار Nimbo", "Raccourci Nimbo", "Nimbo শর্টকাট"],
    ["Nimbo kurulumu", "Nimbo setup", "Nimbo 安装", "Nimbo सेटअप", "Instalación de Nimbo", "إعداد Nimbo", "Installation de Nimbo", "Nimbo সেটআপ"],
    ["Nimbo'ya hoş geldin", "Welcome to Nimbo", "欢迎使用 Nimbo", "Nimbo में आपका स्वागत है", "Bienvenido a Nimbo", "مرحبًا بك في Nimbo", "Bienvenue dans Nimbo", "Nimbo-তে স্বাগতম"],
    ["Birkaç seçim yap ve bitir.", "Pick a few options and finish.", "选择几项后点击完成。", "कुछ विकल्प चुनें और समाप्त करें।", "Elige algunas opciones y termina.", "اختر بعض الخيارات ثم أنهِ.", "Choisissez quelques options et terminez.", "কয়েকটি বিকল্প বেছে শেষ করুন।"],
    ["Masaüstüne kısayol ekle", "Add a desktop shortcut", "添加桌面快捷方式", "डेस्कटॉप शॉर्टकट जोड़ें", "Añadir acceso directo al escritorio", "إضافة اختصار على سطح المكتب", "Ajouter un raccourci sur le bureau", "ডেস্কটপে শর্টকাট যোগ করুন"],
    ["Nimbo simgesi masaüstünde de dursun", "Keep a Nimbo icon on your desktop", "在桌面上放一个 Nimbo 图标", "डेस्कटॉप पर Nimbo आइकन रखें", "Mantén un icono de Nimbo en el escritorio", "أبقِ أيقونة Nimbo على سطح المكتب", "Garder une icône Nimbo sur le bureau", "ডেস্কটপে Nimbo আইকন রাখুন"],
    ["Windows ile birlikte başlasın", "Start with Windows", "随 Windows 启动", "Windows के साथ शुरू हो", "Iniciar con Windows", "البدء مع Windows", "Démarrer avec Windows", "Windows-এর সাথে চালু হোক"],
    ["Bilgisayarı açınca Nimbo da açılsın", "Open Nimbo when you turn on the PC", "开机时自动打开 Nimbo", "पीसी चालू होने पर Nimbo खुले", "Abrir Nimbo al encender el PC", "افتح Nimbo عند تشغيل الكمبيوتر", "Ouvrir Nimbo au démarrage du PC", "পিসি চালু হলে Nimbo খুলুক"],
    ["Başlat menüsünde göster", "Show in the Start menu", "在“开始”菜单中显示", "स्टार्ट मेनू में दिखाएँ", "Mostrar en el menú Inicio", "إظهار في قائمة ابدأ", "Afficher dans le menu Démarrer", "স্টার্ট মেনুতে দেখান"],
    ["Başlat'a \"nimbo\" yazınca bulunsun", "Find it by typing \"nimbo\" in Start", "在“开始”中输入“nimbo”即可找到", "स्टार्ट में \"nimbo\" टाइप करने पर मिले", "Encuéntralo escribiendo \"nimbo\" en Inicio", "اعثر عليه بكتابة \"nimbo\" في ابدأ", "Trouvez-le en tapant \"nimbo\" dans Démarrer", "স্টার্টে \"nimbo\" লিখলে পাওয়া যাবে"],
    ["Kurulumu iptal et", "Cancel setup", "取消安装", "सेटअप रद्द करें", "Cancelar instalación", "إلغاء الإعداد", "Annuler l'installation", "সেটআপ বাতিল করুন"],
    ["Bitir", "Finish", "完成", "समाप्त", "Terminar", "إنهاء", "Terminer", "শেষ"],
    ["Dil", "Language", "语言", "भाषा", "Idioma", "اللغة", "Langue", "ভাষা"],
    ["Sistem dili", "System language", "系统语言", "सिस्टम भाषा", "Idioma del sistema", "لغة النظام", "Langue du système", "সিস্টেমের ভাষা"],
    // hover ipuclari ve acik tema notu
    ["Bu sekmenin ayarları", "Settings for this tab", "此标签页的设置", "इस टैब की सेटिंग्स", "Ajustes de esta pestaña", "إعدادات علامة التبويب هذه", "Réglages de cet onglet", "এই ট্যাবের সেটিংস"],
    ["Adayı açık tut (sabitle)", "Keep island open (pin)", "保持灵动岛展开（固定）", "आइलैंड खुला रखें (पिन)", "Mantener la isla abierta (fijar)", "إبقاء الجزيرة مفتوحة (تثبيت)", "Garder l'îlot ouvert (épingler)", "আইল্যান্ড খোলা রাখুন (পিন)"],
    ["Ayarlar ve görünüm", "Settings and appearance", "设置与外观", "सेटिंग्स और दिखावट", "Ajustes y apariencia", "الإعدادات والمظهر", "Réglages et apparence", "সেটিংস ও চেহারা"],
    ["Genel ayarlar, sürüm ve güncellemeler", "General settings, version, and updates", "常规设置、版本与更新", "सामान्य सेटिंग्स, संस्करण और अपडेट", "Ajustes generales, versión y actualizaciones", "الإعدادات العامة والإصدار والتحديثات", "Réglages généraux, version et mises à jour", "সাধারণ সেটিংস, সংস্করণ ও আপডেট"],
    ["Renkler, saydamlık ve ada boyutu", "Colors, transparency, and island size", "颜色、透明度和灵动岛大小", "रंग, पारदर्शिता और आइलैंड का आकार", "Colores, transparencia y tamaño de la isla", "الألوان والشفافية وحجم الجزيرة", "Couleurs, transparence et taille de l'îlot", "রঙ, স্বচ্ছতা ও আইল্যান্ডের আকার"],
    ["Odaklanma süresi (dakika)", "Focus duration (minutes)", "专注时长（分钟）", "फ़ोकस अवधि (मिनट)", "Duración de enfoque (minutos)", "مدة التركيز (بالدقائق)", "Durée de concentration (minutes)", "ফোকাস সময় (মিনিট)"],
    ["Kısa mola süresi (dakika)", "Short break duration (minutes)", "短休息时长（分钟）", "छोटा ब्रेक (मिनट)", "Duración del descanso corto (minutos)", "مدة الاستراحة القصيرة (بالدقائق)", "Durée de la pause courte (minutes)", "ছোট বিরতির সময় (মিনিট)"],
    ["Tüm turlar bitince uzun mola süresi", "Long break duration after all rounds", "全部轮次后的长休息时长", "सभी राउंड के बाद लंबा ब्रेक", "Descanso largo tras todas las rondas", "مدة الاستراحة الطويلة بعد كل الجولات", "Durée de la pause longue après les cycles", "সব রাউন্ড শেষে দীর্ঘ বিরতির সময়"],
    ["Uzun molaya kadar kaç çalışma turu yapılacağı", "Focus rounds before a long break", "长休息前的工作轮次数", "लंबे ब्रेक से पहले फ़ोकस राउंड", "Rondas antes del descanso largo", "عدد جولات التركيز قبل الاستراحة الطويلة", "Nombre de cycles avant la pause longue", "দীর্ঘ বিরতির আগে কতটি ফোকাস রাউন্ড"],
    ["Sıcaklık birimini °C veya °F olarak seç", "Choose °C or °F for temperature", "选择温度单位（°C 或 °F）", "तापमान इकाई °C या °F चुनें", "Elige °C o °F para la temperatura", "اختر وحدة الحرارة °C أو °F", "Choisir l'unité de température (°C ou °F)", "তাপমাত্রার একক °C বা °F নির্বাচন করুন"],
    ["Rüzgâr hızı birimini km/sa veya mph olarak seç", "Choose km/h or mph for wind speed", "选择风速单位（km/h 或 mph）", "हवा की गति इकाई km/h या mph चुनें", "Elige km/h o mph para el viento", "اختر وحدة سرعة الرياح km/h أو mph", "Choisir l'unité de vitesse du vent (km/h ou mph)", "বাতাসের গতির একক km/h বা mph নির্বাচন করুন"],
    ["Yeni Nimbo sürümü var mı kontrol et", "Check if a new Nimbo version is available", "检查是否有新版 Nimbo", "जाँचें कि Nimbo का नया संस्करण उपलब्ध है या नहीं", "Comprobar si hay una nueva versión de Nimbo", "تحقق من توفر إصدار جديد من Nimbo", "Vérifier si une nouvelle version de Nimbo est disponible", "Nimbo-এর নতুন সংস্করণ আছে কি না দেখুন"],
    ["Nimbo GitHub deposunu tarayıcıda aç", "Open the Nimbo GitHub repository in browser", "在浏览器中打开 Nimbo GitHub 仓库", "ब्राउज़र में Nimbo GitHub रिपॉज़िटरी खोलें", "Abrir el repositorio de Nimbo en GitHub", "افتح مستودع Nimbo على GitHub في المتصفح", "Ouvrir le dépôt GitHub de Nimbo dans le navigateur", "ব্রাউজারে Nimbo GitHub রিপোজিটরি খুলুন"],
    ["Ada arka plan rengini ve saydamlığını ayarla", "Adjust island background color and opacity", "调整灵动岛背景颜色和透明度", "आइलैंड का पृष्ठभूमि रंग और अपारदर्शिता बदलें", "Ajustar el color y opacidad del fondo", "ضبط لون خلفية الجزيرة وشفافيتها", "Régler la couleur de fond et l'opacité de l'îlot", "আইল্যান্ডের পটভূমির রঙ ও স্বচ্ছতা ঠিক করুন"],
    ["Ada yazı rengini ve saydamlığını ayarla", "Adjust island text color and opacity", "调整灵动岛文字颜色和透明度", "आइलैंड के टेक्स्ट का रंग और अपारदर्शिता बदलें", "Ajustar el color y opacidad del texto", "ضبط لون نص الجزيرة وشفافيته", "Régler la couleur du texte et l'opacité de l'îlot", "আইল্যান্ডের লেখার রঙ ও স্বচ্ছতা ঠিক করুন"],
    ["Etkin düğme ve vurgu rengini ayarla", "Adjust active button and accent color", "调整活动按钮和强调色", "सक्रिय बटन और एक्सेंट रंग बदलें", "Ajustar el color de acento y botones activos", "ضبط لون الأزرار النشطة والتمييز", "Régler la couleur d'accentuation et des boutons actifs", "সক্রিয় বোতাম ও অ্যাকসেন্ট রঙ ঠিক করুন"],
    ["Adanın genel ölçeğini büyüt veya küçült", "Scale the overall island size up or down", "放大或缩小灵动岛整体尺寸", "आइलैंड का कुल आकार बड़ा या छोटा करें", "Aumentar o reducir el tamaño general de la isla", "تكبير أو تصغير الحجم العام للجزيرة", "Agrandir ou réduire la taille globale de l'îlot", "আইল্যান্ডের সামগ্রিক আকার বড় বা ছোট করুন"],
    ["Vurgu rengini çalan şarkının albüm kapağından al", "Use the playing track's album cover for accent color", "从正在播放歌曲的专辑封面提取强调色", "चल रहे गाने के एल्बम कवर से एक्सेंट रंग लें", "Tomar el color de acento de la carátula del álbum", "استخدم لون التمييز من غلاف الألبوم الحالي", "Extraire la couleur d'accentuation de la pochette", "চলমান গানের অ্যালবাম কভার থেকে অ্যাকসেন্ট রঙ নিন"],
    ["Windows Açık Tema aktif · düzenlemek için Genel'den kapatın", "Windows Light Theme active · disable in General to edit", "已启用 Windows 浅色主题 · 请在“常规”中关闭以编辑", "Windows लाइट थीम सक्रिय · संपादन हेतु सामान्य में बंद करें", "Tema claro de Windows activo · desactívalo en General para editar", "سمة Windows الفاتحة نشطة · عطّلها من «عام» للتعديل", "Thème clair Windows actif · désactivez-le dans Général pour modifier", "Windows লাইট থিম সক্রিয় · সম্পাদনা করতে সাধারণ থেকে বন্ধ করুন"],
    ["Genel ayarlarda 'Windows temasını izle' açıkken zemin ve yazı renkleri kilitlidir", "Background and text colors are locked while 'Follow Windows theme' is on in General", "当“常规”中开启“跟随 Windows 主题”时，背景和文字颜色会被锁定", "सामान्य में 'Windows थीम अपनाएँ' चालू होने पर पृष्ठभूमि और टेक्स्ट रंग लॉक रहते हैं", "Los colores de fondo y texto están bloqueados mientras 'Seguir tema de Windows' esté activo", "تُقفل ألوان الخلفية والنص أثناء تفعيل «اتباع سمة Windows» في عام", "Les couleurs de fond et de texte sont verrouillées tant que « Suivre le thème Windows » est activé", "সাধারণে 'Windows থিম অনুসরণ' চালু থাকলে পটভূমি ও লেখার রঙ লক থাকে"],
    ["Çalan müziği adada göster ve kontrol et", "Show and control playing music on the island", "在灵动岛上显示并控制正在播放的音乐", "आइलैंड पर चल रहा संगीत दिखाएँ और नियंत्रित करें", "Mostrar y controlar la música en la isla", "إظهار الموسيقى الحالية والتحكم بها في الجزيرة", "Afficher et contrôler la musique dans l'îlot", "আইল্যান্ডে চলমান সংগীত দেখান ও নিয়ন্ত্রণ করুন"],
    ["Şarkı değişince kısa bildirim göster", "Show a brief notification when the track changes", "切换歌曲时显示简短通知", "गाना बदलने पर संक्षिप्त सूचना दिखाएँ", "Mostrar una breve notificación al cambiar de canción", "إظهار إشعار قصير عند تغيّر الأغنية", "Afficher une brève notification au changement de piste", "গান পরিবর্তন হলে সংক্ষিপ্ত বিজ্ঞপ্তি দেখান"],
    ["Ses değişince adada kısa çubuk göster", "Show a brief volume bar on the island when volume changes", "音量变化时在灵动岛显示简短音量条", "वॉल्यूम बदलने पर आइलैंड में संक्षिप्त बार दिखाएँ", "Mostrar una barra breve al cambiar el volumen", "إظهار شريط قصير عند تغيّر مستوى الصوت", "Afficher une barre brève quand le volume change", "ভলিউম পরিবর্তন হলে আইল্যান্ডে সংক্ষিপ্ত বার দেখান"],
    ["Kopyalanan görselleri de pano geçmişine ekle", "Also save copied images to clipboard history", "将复制的图片也保存到剪贴板历史", "कॉपी की गई छवियां भी क्लिपबोर्ड इतिहास में सहेजें", "Guardar también las imágenes copiadas en el historial", "حفظ الصور المنسوخة أيضًا في سجل الحافظة", "Enregistrer aussi les images copiées dans l'historique", "কপি করা ছবিও ক্লিপবোর্ড ইতিহাসে রাখুন"],
    ["Sabitlenmemiş pano öğelerini süre dolunca sil", "Delete unpinned clipboard items after a set time", "超时后自动删除未固定的剪贴板项目", "समय पूरा होने पर अनपिन क्लिपबोर्ड आइटम हटाएँ", "Eliminar elementos no fijados del portapapeles al expirar", "حذف عناصر الحافظة غير المثبتة بعد انتهاء المدة", "Supprimer les éléments non épinglés après le délai", "নির্ধারিত সময় পর আনপিন করা ক্লিপবোর্ড আইটেম মুছুন"],
    ["Sabitlenmemiş pano öğelerinin saklanma süresi", "How long unpinned clipboard items are kept", "未固定剪贴板项目的保留时长", "अनपिन क्लिपबोर्ड आइटम रखने की अवधि", "Tiempo que se conservan los elementos no fijados", "مدة الاحتفاظ بعناصر الحافظة غير المثبتة", "Durée de conservation des éléments non épinglés", "আনপিন করা ক্লিপবোর্ড আইটেম কতক্ষণ রাখা হবে"],
    ["Cihaz bağlanınca veya pil azalınca bildir", "Notify when a device connects or battery is low", "设备连接或电量低时通知", "डिवाइस कनेक्ट होने या बैटरी कम होने पर सूचित करें", "Avisar al conectar un dispositivo o tener batería baja", "التنبيه عند توصيل جهاز أو انخفاض البطارية", "Notifier à la connexion d'un appareil ou batterie faible", "ডিভাইস সংযুক্ত হলে বা ব্যাটারি কমলে জানান"],
    ["Düşük pil uyarısının verileceği yüzde", "Battery percentage threshold for low-battery alerts", "触发低电量提醒的电量百分比", "कम बैटरी चेतावनी का प्रतिशत", "Porcentaje al que se envía la alerta de batería baja", "نسبة البطارية التي يظهر عندها تنبيه الانخفاض", "Seuil de pourcentage pour l'alerte de batterie faible", "কম ব্যাটারির সতর্কতা দেওয়ার শতাংশ"],
    ["Tam ekran oyun/maç bitince düşük pilleri hatırlat", "Remind about low batteries after a fullscreen game", "全屏游戏结束后提醒低电量设备", "फ़ुलस्क्रीन गेम के बाद कम बैटरी की याद दिलाएँ", "Recordar baterías bajas al salir de un juego a pantalla completa", "التذكير بالبطاريات المنخفضة بعد اللعب بملء الشاشة", "Rappeler les batteries faibles après un jeu plein écran", "ফুলস্ক্রিন গেম শেষে কম ব্যাটারির কথা মনে করান"],
    ["Pil uyarılarında kısa bildirim sesi çal", "Play a short sound for battery alerts", "电量提醒时播放提示音", "बैटरी अलर्ट पर छोटी ध्वनि बजाएँ", "Reproducir un sonido breve en alertas de batería", "تشغيل صوت قصير عند تنبيهات البطارية", "Jouer un son bref lors des alertes de batterie", "ব্যাটারি সতর্কতায় ছোট শব্দ বাজান"],
    ["İnternet kesilince veya geri gelince bildir", "Notify when internet disconnects or reconnects", "断网或恢复连接时通知", "इंटरनेट कटने या वापस आने पर सूचित करें", "Avisar cuando se pierda o recupere internet", "التنبيه عند انقطاع الإنترنت أو عودته", "Notifier en cas de coupure ou retour d'internet", "ইন্টারনেট বিচ্ছিন্ন হলে বা ফিরে এলে জানান"],
    ["Yeni Nimbo sürümü çıkınca adada bildir", "Notify on the island when a new Nimbo version is out", "有新版 Nimbo 时在灵动岛通知", "Nimbo का नया संस्करण आने पर आइलैंड में सूचित करें", "Avisar en la isla cuando salga una nueva versión de Nimbo", "التنبيه في الجزيرة عند توفر إصدار جديد من Nimbo", "Notifier dans l'îlot lorsqu'une mise à jour de Nimbo sort", "Nimbo-এর নতুন সংস্করণ এলে আইল্যান্ডে জানান"],
    ["Saati 12 saatlik (AM/PM) biçimde göster", "Display clock in 12-hour (AM/PM) format", "以 12 小时制（AM/PM）显示时间", "घड़ी को 12-घंटे (AM/PM) प्रारूप में दिखाएँ", "Mostrar la hora en formato de 12 horas (AM/PM)", "عرض الساعة بنظام 12 ساعة (AM/PM)", "Afficher l'heure au format 12 heures (AM/PM)", "ঘড়ি ১২-ঘণ্টা (AM/PM) ফরম্যাটে দেখান"],
    ["Saat kartında saniyeyi de göster", "Also show seconds on the clock card", "在时钟卡片中同时显示秒数", "घड़ी कार्ड में सेकंड भी दिखाएँ", "Mostrar también los segundos en el reloj", "إظهار الثواني أيضًا في بطاقة الساعة", "Afficher aussi les secondes sur l'horloge", "ঘড়ির কার্ডে সেকেন্ডও দেখান"],
    ["Zamanlayıcı bitince oyundayken de uyar", "Show timer finished alert even during fullscreen games", "全屏游戏时也显示计时结束提醒", "फ़ुलस्क्रीन गेम के दौरान भी टाइमर अलर्ट दिखाएँ", "Mostrar alerta del temporizador incluso en juegos", "إظهار تنبيه انتهاء المؤقت حتى أثناء اللعب", "Afficher l'alerte du minuteur même en jeu", "গেম চলাকালেও টাইমার শেষের সতর্কতা দেখান"],
    ["Zamanlayıcı bitince uyarı sesi çal", "Play an alert sound when the timer finishes", "计时结束时播放提示音", "टाइमर पूरा होने पर अलर्ट ध्वनि बजाएँ", "Reproducir un sonido al finalizar el temporizador", "تشغيل صوت تنبيه عند انتهاء المؤقت", "Jouer un son d'alerte à la fin du minuteur", "টাইমার শেষ হলে সতর্কতা শব্দ বাজান"],
    ["Caps Lock / Num Lock değişince kısa göster", "Briefly show Caps Lock / Num Lock state changes", "Caps Lock / Num Lock 切换时简短提示", "Caps Lock / Num Lock बदलने पर संक्षेप में दिखाएँ", "Mostrar brevemente cambios de Caps / Num Lock", "إظهار تغيّر Caps / Num Lock لفترة وجيزة", "Afficher brièvement l'état de Caps / Num Lock", "Caps Lock / Num Lock পরিবর্তন হলে সংক্ষেপে দেখান"],
    ["Kamera kullanılırken adada yeşil ışık yak", "Show a green light on the island when camera is active", "摄像头使用时在灵动岛亮起绿灯", "कैमरा उपयोग में होने पर आइलैंड पर हरी बत्ती दिखाएँ", "Encender luz verde en la isla al usar la cámara", "إضاءة مؤشر أخضر في الجزيرة عند استخدام الكاميرا", "Allumer un voyant vert quand la caméra est utilisée", "ক্যামেরা চালু থাকলে আইল্যান্ডে সবুজ আলো দেখান"],
    ["Mikrofondan ses gelince turuncu ışık yak", "Show an orange light when microphone picks up audio", "麦克风检测到声音时亮起橙灯", "माइक में आवाज़ आने पर नारंगी बत्ती दिखाएँ", "Encender luz naranja cuando el micrófono capte audio", "إضاءة مؤشر برتقالي عند التقاط صوت من الميكروفون", "Allumer un voyant orange quand le micro capte un son", "মাইক্রোফোনে শব্দ এলে কমলা আলো দেখান"],
    ["Tam ekran uygulama veya oyunda adayı gizle", "Hide the island during fullscreen apps or games", "全屏应用或游戏时隐藏灵动岛", "फ़ुलस्क्रीन ऐप या गेम में आइलैंड छिपाएँ", "Ocultar la isla en juegos o apps a pantalla completa", "إخفاء الجزيرة أثناء التطبيقات أو الألعاب بملء الشاشة", "Masquer l'îlot dans les jeux ou apps plein écran", "ফুলস্ক্রিন অ্যাপ বা গেমে আইল্যান্ড লুকান"],
    ["Ada kapalıyken üstte müzikle dalgalanan ince ışık çizgisi", "Thin top light bar that pulses with music when closed", "关闭时顶部随音乐律动的细光条", "बंद रहने पर ऊपर संगीत के साथ चमकती पतली रेखा", "Línea de luz superior que pulsa con la música al cerrar", "شريط ضوئي رفيع في الأعلى يتفاعل مع الموسيقى عند الإغلاق", "Fine ligne lumineuse en haut qui pulse avec la musique", "বন্ধ থাকলে উপরে সংগীতের সাথে স্পন্দিত পাতলা আলো"],
    ["Bilgisayar açılınca Nimbo kendiliğinden başlasın", "Start Nimbo automatically when Windows boots", "开机时自动启动 Nimbo", "Windows चालू होने पर Nimbo अपने आप शुरू हो", "Iniciar Nimbo automáticamente al encender el PC", "تشغيل Nimbo تلقائيًا عند بدء تشغيل Windows", "Lancer Nimbo automatiquement au démarrage de Windows", "Windows চালু হলেই Nimbo স্বয়ংক্রিয়ভাবে শুরু হোক"],
    ["Tüm bildirim ve ışıkları geçici olarak sustur", "Temporarily mute all notifications and indicator lights", "暂时静音所有通知和指示灯", "सभी सूचनाएँ और बत्तियाँ अस्थायी रूप से बंद करें", "Silenciar temporalmente notificaciones y luces", "كتم جميع الإشعارات والمؤشرات مؤقتًا", "Couper temporairement les notifications et voyants", "সব বিজ্ঞপ্তি ও সূচক আলো সাময়িকভাবে বন্ধ রাখুন"],
    ["Windows açık/koyu temasına göre ada rengini otomatik değiştir", "Automatically match island colors to Windows light/dark theme", "根据 Windows 浅色/深色主题自动切换灵动岛配色", "Windows लाइट/डार्क थीम के अनुसार रंग अपने आप बदलें", "Adaptar los colores al tema claro/oscuro de Windows", "تبديل ألوان الجزيرة تلقائيًا حسب سمة Windows", "Adapter automatiquement les couleurs au thème Windows", "Windows লাইট/ডার্ক থিম অনুযায়ী রঙ স্বয়ংক্রিয়ভাবে বদলান"],
    ["Hareket etmesin (yoksay)", "Don't react to (ignore)", "不随其律动（忽略）", "प्रतिक्रिया न दें (अनदेखा करें)", "No reaccionar (ignorar)", "تجاهل الحركة (استثناء)", "Ne pas réagir (ignorer)", "প্রতিক্রিয়া করবেন না (উপেক্ষা করুন)"],
    ["Açık medya uygulaması yok", "No active media apps", "暂无正在运行的媒体应用", "कोई सक्रिय मीडिया ऐप नहीं", "No hay apps multimedia activas", "لا توجد تطبيقات وسائط نشطة", "Aucune application média active", "কোনো সক্রিয় মিডিয়া অ্যাপ নেই"],
    ["Bu uygulama çalarken ada ve ışık hareket etmesin", "Keep the island and light bar still while this app plays", "此应用播放时灵动岛和光条保持静止", "इस ऐप के चलते समय आइलैंड और लाइट स्थिर रहें", "Mantén la isla y la luz quietas mientras esta app reproduce", "أبقِ الجزيرة والشريط ثابتين أثناء تشغيل هذا التطبيق", "Garder l'îlot et la barre fixes pendant la lecture de cette app", "এই অ্যাপ চলার সময় আইল্যান্ড ও আলো স্থির রাখুন"],
    ["Notlar", "Notes", "便签", "नोट्स", "Notas", "الملاحظات", "Notes", "নোট"],
    ["Not veya hatırlatıcı yaz (ör. 18:30 ara, 20dk mola)", "Write a note or reminder (e.g. 18:30 call, 20m break)", "输入便签或提醒（如 18:30 打电话、20m 休息）", "नोट या रिमाइंडर लिखें (जैसे 18:30 कॉल, 20dk ब्रेक)", "Escribe una nota o recordatorio (ej. 18:30 llamar, 20m pausa)", "اكتب ملاحظة أو تذكيرًا (مثل 18:30 اتصال، 20dk استراحة)", "Écrire une note ou un rappel (ex. 18:30 appel, 20m pause)", "নোট বা রিমাইন্ডার লিখুন (যেমন 18:30 কল, 20m বিরতি)"],
    ["Henüz not yok", "No notes yet", "暂无便签", "अभी कोई नोट नहीं", "Aún no hay notas", "لا توجد ملاحظات بعد", "Aucune note pour l'instant", "এখনো কোনো নোট নেই"],
    ["Wi-Fi", "Wi-Fi", "Wi-Fi", "Wi-Fi", "Wi-Fi", "Wi-Fi", "Wi-Fi", "Wi-Fi"],
    ["Bluetooth", "Bluetooth", "蓝牙", "ब्लूटूथ", "Bluetooth", "البلوتوث", "Bluetooth", "ব্লুটুথ"],
    ["Büyütülmüş pencerede ince şerit", "Thin bar on maximized windows", "窗口最大化时自动缩成细条", "मैक्सिमाइज़ विंडो पर पतली पट्टी", "Barra fina con ventanas maximizadas", "شريط رفيع عند تكبير النوافذ", "Barre fine sur fenêtre agrandie", "ম্যাক্সিমাইজড উইন্ডোতে সরু বার"],
    ["Tümü", "All", "全部", "सभी", "Todo", "الكل", "Tout", "সব"],
    ["Resim", "Images", "图片", "चित्र", "Imágenes", "صور", "Images", "ছবি"],
    ["Link", "Links", "链接", "लिंक", "Enlaces", "روابط", "Liens", "লিংক"],
    ["Senkronize şarkı sözleri", "Synced lyrics", "同步歌词", "सिंक किए गए बोल", "Letras sincronizadas", "كلمات متزامنة", "Paroles synchronisées", "সিঙ্ক করা লিরিক্স"],
    ["Müzik sekmesinde anlık şarkı sözlerini göster", "Show live synced lyrics in the Music tab", "在音乐标签页显示实时同步歌词", "संगीत टैब में लाइव सिंक किए गए बोल दिखाएँ", "Mostrar letras sincronizadas en vivo en la pestaña Música", "عرض الكلمات المتزامنة في تبويب الموسيقى", "Afficher les paroles synchronisées dans l'onglet Musique", "সঙ্গীত ট্যাবে লাইভ সিঙ্ক করা লিরিক্স দেখান"],
    ["Dönüştürücü", "Converter", "格式转换", "कनवर्टर", "Convertidor", "محول الصيغ", "Convertisseur", "কনভার্টার"],
    ["Metin", "Text", "文本", "टेक्स्ट", "Texto", "نص", "Texte", "টেক্সট"],
    ["Bırak, dönüştürülsün", "Drop to convert", "松开即可转换", "कन्वर्ट करने के लिए छोड़ें", "Suelta para convertir", "أفلت للتحويل", "Déposer pour convertir", "কনভার্ট করতে ছাড়ুন"],
    ["Dosya seç veya buraya sürükle", "Choose a file or drop it here", "选择文件或拖放到此处", "फ़ाइल चुनें या यहाँ खींचें", "Elige un archivo o arrástralo aquí", "اختر ملفًا أو اسحبه هنا", "Choisir un fichier ou le déposer ici", "ফাইল বেছে নিন বা এখানে টেনে আনুন"],
    ["Resim · Ses · Video · Belge", "Image · Audio · Video · Document", "图片 · 音频 · 视频 · 文档", "चित्र · ऑडियो · वीडियो · दस्तावेज़", "Imagen · Audio · Video · Documento", "صورة · صوت · فيديو · مستند", "Image · Audio · Vidéo · Document", "ছবি · অডিও · ভিডিও · নথি"],
    ["Dosya seç", "Choose file", "选择文件", "फ़ाइल चुनें", "Elegir archivo", "اختر ملفًا", "Choisir un fichier", "ফাইল বাছুন"],
    ["Hedef biçimi seç:", "Convert to:", "转换为：", "इसमें बदलें:", "Convertir a:", "تحويل إلى:", "Convertir en :", "রূপান্তর করুন:"],
    ["İptal", "Cancel", "取消", "रद्द करें", "Cancelar", "إلغاء", "Annuler", "বাতিল"],
    ["İptal edildi", "Cancelled", "已取消", "रद्द किया गया", "Cancelado", "تم الإلغاء", "Annulé", "বাতিল করা হয়েছে"],
    ["Klasörde göster", "Show in folder", "在文件夹中显示", "फ़ोल्डर में दिखाएँ", "Mostrar en carpeta", "إظهار في المجلد", "Afficher dans le dossier", "ফোল্ডারে দেখান"],
    ["Yeni dosya", "New file", "新文件", "नई फ़ाइल", "Nuevo archivo", "ملف جديد", "Nouveau fichier", "নতুন ফাইল"],
    ["Orijinal dosyanın yanında", "Next to the original, which is unchanged", "已保存在原文件旁（原文件未改动）", "मूल फ़ाइल के पास सहेजा गया", "Junto al original, sin modificarlo", "بجانب الملف الأصلي دون تعديله", "À côté de l'original, inchangé", "মূল ফাইলের পাশেই সংরক্ষিত"],
    ["Kaydedildi: {ad}", "Saved as {ad}", "已保存：{ad}", "{ad} के रूप में सहेजा गया", "Guardado como {ad}", "تم الحفظ: {ad}", "Enregistré : {ad}", "সংরক্ষিত: {ad}"],
    ["{n} dosya kaydedildi", "{n} files saved", "已保存 {n} 个文件", "{n} फ़ाइलें सहेजी गईं", "{n} archivos guardados", "تم حفظ {n} ملفات", "{n} fichiers enregistrés", "{n}টি ফাইল সংরক্ষিত"],
    ["Dönüştürülemeyen: {n}", "Failed: {n}", "未转换：{n}", "विफल: {n}", "Fallidos: {n}", "فشل: {n}", "Échec : {n}", "ব্যর্থ: {n}"],
    ["Önce devam eden dönüşümü bekle", "Wait for the current conversion first", "请先等待当前转换完成", "पहले चल रहे रूपांतरण की प्रतीक्षा करें", "Espera a que termine la conversión actual", "انتظر انتهاء التحويل الحالي أولاً", "Attendez d'abord la conversion en cours", "আগে চলমান রূপান্তর শেষ হওয়া পর্যন্ত অপেক্ষা করুন"],
    ["Bu dosya türü dönüştürülemiyor", "That kind of file can't be converted", "不支持转换此文件类型", "इस प्रकार की फ़ाइल को बदला नहीं जा सकता", "Ese tipo de archivo no se puede convertir", "لا يمكن تحويل هذا النوع من الملفات", "Ce type de fichier ne peut pas être converti", "এই ধরনের ফাইল রূপান্তর করা যায় না"],
    ["Microsoft Office veya LibreOffice gerekli", "Microsoft Office or LibreOffice is required", "需要 Microsoft Office 或 LibreOffice", "Microsoft Office या LibreOffice आवश्यक है", "Se requiere Microsoft Office o LibreOffice", "يتطلب Microsoft Office أو LibreOffice", "Microsoft Office ou LibreOffice requis", "Microsoft Office বা LibreOffice প্রয়োজন"],
    ["Dönüştürülecek dosyalar", "Files to convert", "要转换的文件", "बदलने के लिए फ़ाइलें", "Archivos para convertir", "ملفات للتحويل", "Fichiers à convertir", "রূপান্তরের জন্য ফাইল"],
    ["Dönüştürülebilir dosyalar", "Convertible files", "可转换的文件", "रूपांतरण योग्य फ़ाइलें", "Archivos convertibles", "ملفات قابلة للتحويل", "Fichiers convertibles", "রূপান্তরযোগ্য ফাইল"],
    ["{n} resim", "{n} pictures", "{n} 张图片", "{n} चित्र", "{n} imágenes", "{n} صور", "{n} images", "{n}টি ছবি"],
    ["{n} ses dosyası", "{n} audio files", "{n} 个音频", "{n} ऑडियो फ़ाइलें", "{n} archivos de audio", "{n} ملفات صوتية", "{n} fichiers audio", "{n}টি অডিও ফাইল"],
    ["{n} video", "{n} videos", "{n} 个视频", "{n} वीडियो", "{n} videos", "{n} مقاطع فيديو", "{n} vidéos", "{n}টি ভিডিও"],
    ["{n} belge", "{n} documents", "{n} 个文档", "{n} दस्तावेज़", "{n} documentos", "{n} مستندات", "{n} documents", "{n}টি নথি"],
    ["{n} PDF", "{n} PDFs", "{n} 个 PDF", "{n} PDF", "{n} PDF", "{n} ملفات PDF", "{n} PDF", "{n}টি PDF"],
    ["{n} tablo", "{n} spreadsheets", "{n} 个表格", "{n} स्प्रेडशीट", "{n} hojas de cálculo", "{n} جداول بيانات", "{n} feuilles de calcul", "{n}টি স্প্রেডশীট"],
    ["{n} sunum", "{n} presentations", "{n} 个演示文稿", "{n} प्रस्तुतियाँ", "{n} presentaciones", "{n} عروض تقديمية", "{n} présentations", "{n}টি প্রেজেন্টেশন"],
    ["Windows bu dosya biçimini desteklemiyor", "Windows doesn't support this file's format", "Windows 不支持此文件格式", "Windows इस फ़ाइल प्रारूप का समर्थन नहीं करता", "Windows no admite el formato de este archivo", "لا يدعم Windows تنسيق هذا الملف", "Windows ne prend pas en charge ce format", "Windows এই ফাইল ফরম্যাট সমর্থন করে না"],
    ["Bu dosya seçilen biçime dönüştürülemiyor", "This file can't be converted to that format", "此文件无法转换为该格式", "इस फ़ाइल को उस प्रारूप में नहीं बदला जा सकता", "Este archivo no se puede convertir a ese formato", "لا يمكن تحويل هذا الملف إلى تلك الصيغة", "Ce fichier ne peut pas être converti dans ce format", "এই ফাইলটি ওই ফরম্যাটে রূপান্তর করা যাবে না"],
    ["Bu dosya dönüştürülemedi", "This file couldn't be converted", "无法转换此文件", "इस फ़ाइल को बदला नहीं जा सका", "No se pudo convertir este archivo", "تعذر تحويل هذا الملف", "Ce fichier n'a pas pu être converti", "এই ফাইলটি রূপান্তর করা যায়নি"],
    ["Bu dosya şifre korumalı", "That file is password-protected", "该文件受密码保护", "यह फ़ाइल पासवर्ड से सुरक्षित है", "Ese archivo tiene contraseña", "هذا الملف محمي بكلمة مرور", "Ce fichier est protégé par un mot de passe", "এই ফাইলটি পাসওয়ার্ড সুরক্ষিত"],
    ["Bu PDF okunamadı", "That PDF couldn't be read", "无法读取该 PDF", "वह PDF पढ़ा नहीं जा सका", "No se pudo leer ese PDF", "تعذرت قراءة ملف PDF", "Impossible de lire ce PDF", "ওই PDF পড়া যায়নি"],
    ["Resimler için yeterli yer yok", "Not enough space for images", "没有足够空间保存图片", "चित्रों के लिए पर्याप्त जगह नहीं है", "No hay suficiente espacio para las imágenes", "لا توجد مساحة كافية للصور", "Espace insuffisant pour les images", "ছবির জন্য পর্যাপ্ত জায়গা নেই"],
    ["Windows bu resmi okuyamadı", "Windows couldn't read that image", "Windows 无法读取此图片", "Windows इस चित्र को नहीं पढ़ सका", "Windows no pudo leer esa imagen", "تعذر على Windows قراءة هذه الصورة", "Windows n'a pas pu lire cette image", "Windows এই ছবিটি পড়তে পারেনি"],
    ["Windows resim desteği bulunamadı", "Windows image support is missing", "缺少 Windows 图片支持", "Windows चित्र समर्थन उपलब्ध नहीं है", "Falta el soporte de imágenes de Windows", "دعم الصور في Windows غير متوفر", "La prise en charge d'images Windows est manquante", "Windows ছবি সমর্থন অনুপস্থিত"],
    ["Resim yazılamadı", "The image couldn't be written", "无法写入图片", "चित्र लिखा नहीं जा सका", "No se pudo escribir la imagen", "تعذرت كتابة الصورة", "Impossible d'écrire l'image", "ছবি লেখা যায়নি"],
    ["Bu klasöre yazılamadı", "That folder couldn't be written to", "无法写入该文件夹", "उस फ़ोल्डर में लिखा नहीं जा सका", "No se pudo escribir en esa carpeta", "تعذرت الكتابة في هذا المجلد", "Impossible d'écrire dans ce dossier", "ওই ফোল্ডারে লেখা যায়নি"],
    ["Dosya adı geçersiz", "Invalid file name", "文件名无效", "अमान्य फ़ाइल नाम", "Nombre de archivo no válido", "اسم الملف غير صالح", "Nom de fichier invalide", "ফাইলের নাম অবৈধ"],
    ["Çalışma klasörü oluşturulamadı", "Couldn't create working folder", "无法创建工作文件夹", "कार्य फ़ोल्डर नहीं बन सका", "No se pudo crear la carpeta de trabajo", "تعذر إنشاء مجلد العمل", "Impossible de créer le dossier de travail", "ওয়ার্কিং ফোল্ডার তৈরি করা যায়নি"],
    ["Dosyadan çıktı alınamadı", "Nothing came out of that file", "未能从该文件生成输出", "उस फ़ाइल से कोई आउटपुट नहीं मिला", "No se generó salida de ese archivo", "لم ينتج أي مخرج من هذا الملف", "Aucun résultat obtenu depuis ce fichier", "ওই ফাইল থেকে কোনো আউটপুট পাওয়া যায়নি"],
    ["LibreOffice bulunamadı", "LibreOffice wasn't found", "未找到 LibreOffice", "LibreOffice नहीं मिला", "No se encontró LibreOffice", "لم يتم العثور على LibreOffice", "LibreOffice introuvable", "LibreOffice পাওয়া যায়নি"],
    ["LibreOffice bu dosyayı dönüştüremedi", "LibreOffice couldn't convert that file", "LibreOffice 无法转换该文件", "LibreOffice इस फ़ाइल को नहीं बदल सका", "LibreOffice no pudo convertir ese archivo", "تعذر على LibreOffice تحويل هذا الملف", "LibreOffice n'a pas pu convertir ce fichier", "LibreOffice এই ফাইলটি রূপান্তর করতে পারেনি"],
    ["LibreOffice çok uzun sürdü", "LibreOffice took too long", "LibreOffice 耗时过长", "LibreOffice ने बहुत अधिक समय लिया", "LibreOffice tardó demasiado", "استغرق LibreOffice وقتًا طويلاً", "LibreOffice a pris trop de temps", "LibreOffice অনেক সময় নিয়েছে"],
    ["Office çok uzun sürdü", "Office took too long", "Office 耗时过长", "Office ने बहुत अधिक समय लिया", "Office tardó demasiado", "استغرق Office وقتًا طويلاً", "Office a pris trop de temps", "Office অনেক সময় নিয়েছে"],
    ["Office bu dosyayı dönüştüremedi", "Office couldn't convert that file", "Office 无法转换该文件", "Office इस फ़ाइल को नहीं बदल सका", "Office no pudo convertir ese archivo", "تعذر على Office تحويل هذا الملف", "Office n'a pas pu convertir ce fichier", "Office এই ফাইলটি রূপান্তর করতে পারেনি"],
    ["Office başlatılamadı", "Office couldn't be started", "无法启动 Office", "Office शुरू नहीं हो सका", "No se pudo iniciar Office", "تعذر تشغيل Office", "Impossible de démarrer Office", "Office চালু করা যায়নি"],
    ["Bu dosya okunamadı", "That file couldn't be read", "无法读取该文件", "वह फ़ाइल पढ़ी नहीं जा सकी", "No se pudo leer ese archivo", "تعذرت قراءة هذا الملف", "Impossible de lire ce fichier", "ওই ফাইলটি পড়া যায়নি"],
    ["Raf", "Shelf", "暂存架", "शेल्फ", "Estante", "الرف", "Étagère", "শেলফ"],
    ["Rafa koy", "Drop on Shelf", "放到暂存架", "शेल्फ पर रखें", "Poner en estante", "وضع في الرف", "Mettre sur l'étagère", "শেলফে রাখুন"],
    ["Dönüştür", "Convert", "转换", "बदलें", "Convertir", "تحويل", "Convertir", "রূপান্তর"],
    ["Dosyayı geçici tut, sonra sürükle", "Hold file temporarily, drag out later", "暂存文件，稍后拖出", "फ़ाइल अस्थायी रखें, बाद में खींचें", "Guarda el archivo y arrástralo luego", "احفظ الملف مؤقتًا ثم اسحبه", "Garder le fichier puis le glisser", "ফাইল সাময়িকভাবে রাখুন, পরে টানুন"],
    ["Çek", "Capture", "截图", "कैप्चर", "Capturar", "التقاط", "Capturer", "ক্যাপচার"],
    ["Ekran görüntüsü al", "Take a screenshot", "截取屏幕截图", "स्क्रीनशॉट लें", "Tomar captura de pantalla", "التقاط لقطة شاشة", "Prendre une capture d'écran", "স্ক্রিনশট নিন"],
    ["Ekran görüntüsü", "Screenshot", "屏幕截图", "स्क्रीनशॉट", "Captura de pantalla", "لقطة شاشة", "Capture d'écran", "স্ক্রিনশট"],
    ["Alan seç · Enter: tam ekran · Esc: iptal", "Select area · Enter: full screen · Esc: cancel", "选择区域 · Enter：全屏 · Esc：取消", "क्षेत्र चुनें · Enter: पूर्ण स्क्रीन · Esc: रद्द", "Selecciona área · Enter: pantalla completa · Esc: cancelar", "حدد المنطقة · Enter: ملء الشاشة · Esc: إلغاء", "Sélectionner une zone · Entrée : plein écran · Échap : annuler", "এলাকা বাছুন · Enter: ফুল স্ক্রিন · Esc: বাতিল"],
    ["Kalem", "Pen", "画笔", "पेन", "Lápiz", "قلم", "Stylo", "কলম"],
    ["Fosforlu", "Highlighter", "荧光笔", "हाइलाइटर", "Resaltador", "تمييز", "Surligneur", "হাইলাইটার"],
    ["Ok", "Arrow", "箭头", "तीर", "Flecha", "سهم", "Flèche", "তীর"],
    ["Kutu", "Box", "方框", "बॉक्स", "Cuadro", "مربع", "Cadre", "বক্স"],
    ["Çizgi", "Line", "直线", "रेखा", "Línea", "خط", "Ligne", "রেখা"],
    ["Daire", "Circle", "圆形", "वृत्त", "Círculo", "دائرة", "Cercle", "বৃত্ত"],
    ["Palet", "Palette", "调色板", "पैलेट", "Paleta", "لوحة ألوان", "Palette", "প্যালেট"],
    ["Geri al", "Undo", "撤销", "पूर्ववत", "Deshacer", "تراجع", "Annuler", "পূর্বাবস্থা"],
    ["Kopyala", "Copy", "复制", "कॉपी", "Copiar", "نسخ", "Copier", "কপি"],
    ["Kaydet", "Save", "保存", "सहेजें", "Guardar", "حفظ", "Enregistrer", "সংরক্ষণ"],
    ["Kaydedildi", "Saved", "已保存", "सहेजा गया", "Guardado", "تم الحفظ", "Enregistré", "সংরক্ষিত"],
    ["Hızlı", "Quick", "快捷", "त्वरित", "Rápido", "سريع", "Rapide", "দ্রুত"],
    ["Açık#hizli", "On", "开启", "चालू", "Activado", "مفتوح", "Activé", "চালু"],
    ["Sessiz", "Muted", "静音", "म्यूट", "Silencio", "صامت", "Muet", "নিঃশব্দ"],
    ["Renk seçici", "Color picker", "取色器", "रंग चयनकर्ता", "Selector de color", "منتقي الألوان", "Pipette", "রঙ বাছাইকারী"],
    ["Ekranı kilitle", "Lock screen", "锁屏", "स्क्रीन लॉक करें", "Bloquear pantalla", "قفل الشاشة", "Verrouiller l'écran", "স্ক্রিন লক করুন"],
    ["Uyku modu", "Sleep", "睡眠", "स्लीप", "Suspender", "وضع السكون", "Mettre en veille", "স্লিপ"],
    ["Emin misin?", "Are you sure?", "确定吗？", "क्या आप निश्चित हैं?", "¿Estás seguro?", "هل أنت متأكد؟", "Êtes-vous sûr ?", "আপনি কি নিশ্চিত?"],
    ["Özet", "Overview", "概览", "सारांश", "Resumen", "ملخص", "Aperçu", "সংক্ষিপ্ত"],
    ["Görevler", "Tasks", "任务", "कार्य", "Tareas", "المهام", "Tâches", "টাস্ক"],
    ["Rengi değiştir", "Change color", "更改颜色", "रंग बदलें", "Cambiar color", "تغيير اللون", "Changer de couleur", "রঙ বদলান"],
    ["Uygulamayı kapat", "Close app", "关闭应用", "ऐप बंद करें", "Cerrar aplicación", "إغلاق التطبيق", "Fermer l'application", "অ্যাপ বন্ধ করুন"],
    ["Zorla kapat", "Force close", "强制关闭", "ज़बरदस्ती बंद करें", "Forzar cierre", "إغلاق إجباري", "Forcer la fermeture", "জোর করে বন্ধ করুন"],
    ["Açık uygulama yok", "No open apps", "没有打开的应用", "कोई खुला ऐप नहीं", "No hay apps abiertas", "لا توجد تطبيقات مفتوحة", "Aucune application ouverte", "কোনো খোলা অ্যাপ নেই"],
    ["{n} karakter", "{n} chars", "{n} 个字符", "{n} अक्षर", "{n} caracteres", "{n} حرف", "{n} car.", "{n} অক্ষর"],
    ["{n} satır", "{n} lines", "{n} 行", "{n} पंक्तियाँ", "{n} líneas", "{n} أسطر", "{n} lignes", "{n} লাইন"],
    ["Bir pencere tam ekran büyütüldüğünde adayı ince şeride küçült", "Shrink island to a thin bar when a window is maximized", "窗口最大化时将灵动岛缩成细条", "विंडो मैक्सिमाइज़ होने पर आइलैंड को पतली पट्टी में बदलें", "Encoger la isla a una barra fina al maximizar una ventana", "تصغير الجزيرة لشريط رفيع عند تكبير نافذة", "Réduire l'îlot en barre fine quand une fenêtre est agrandie", "উইন্ডো ম্যাক্সিমাইজ হলে আইল্যান্ড সরু বারে ছোট করুন"],
    ["Ada yazı rengini ayarla", "Adjust island text color", "调整灵动岛文字颜色", "आइलैंड टेक्स्ट रंग बदलें", "Ajustar color del texto", "ضبط لون نص الجزيرة", "Régler la couleur du texte", "আইল্যান্ড লেখার রঙ ঠিক করুন"],
    ["Tüm adanın genel saydamlığını ayarla", "Adjust overall island opacity", "调整灵动岛整体不透明度", "आइलैंड की समग्र अपारदर्शिता बदलें", "Ajustar opacidad general de la isla", "ضبط شفافية الجزيرة العامة", "Régler l'opacité globale de l'îlot", "পুরো আইল্যান্ডের স্বচ্ছতা ঠিক করুন"],
    ["Doygunluk ve parlaklık seç", "Pick saturation and brightness", "选择饱和度和亮度", "संतृप्ति और चमक चुनें", "Elegir saturación y brillo", "اختر التشبع والسطوع", "Choisir saturation et luminosité", "স্যাচুরেশন ও উজ্জ্বলতা বাছুন"],
    ["Renk tonunu seç", "Pick hue", "选择色调", "रंग टोन चुनें", "Elegir tono", "اختر درجة اللون", "Choisir la teinte", "রঙের টোন বাছুন"],
    ["Hazır renk seç", "Pick preset color", "选择预设颜色", "प्रीसेट रंग चुनें", "Elegir color predefinido", "اختر لونًا جاهزًا", "Choisir une couleur prédéfinie", "প্রিসেট রঙ বাছুন"],
    ["Ekran parlaklıklarına dön", "Back to display brightness", "返回屏幕亮度", "स्क्रीन चमक पर लौटें", "Volver al brillo de pantalla", "العودة إلى سطوع الشاشة", "Retour à la luminosité", "স্ক্রিন উজ্জ্বলতায় ফিরুন"],
    ["Ekranların mavi ışık filtresini ayarla", "Adjust display blue light filter", "调整屏幕蓝光过滤", "नीली रोशनी फ़िल्टर समायोजित करें", "Ajustar filtro de luz azul", "ضبط مرشح الضوء الأزرق", "Régler le filtre lumière bleue", "ব্লু লাইট ফিল্টার ঠিক করুন"],
    ["Mavi ışığı gün batımına veya saat aralığına göre otomatik aç", "Auto-enable blue light at sunset or on schedule", "按日落或时间段自动开启蓝光过滤", "सूर्यास्त या समय के अनुसार नीली रोशनी स्वतः चालू करें", "Activar luz azul al atardecer o por horario", "تفعيل الضوء الأزرق تلقائيًا عند الغروب أو حسب الجدول", "Activer automatiquement la lumière bleue au coucher du soleil ou selon l'horaire", "সূর্যাস্ত বা সময়সূচি অনুযায়ী স্বয়ংক্রিয়ভাবে ব্লু লাইট চালু করুন"],
    ["Çark", "Wheel", "轮盘", "व्हील", "Ruleta", "عجلة", "Roue", "হুইল"],
    ["DND", "DND", "勿扰", "डीएनडी", "No molestar", "عدم الإزعاج", "NPD", "ডিএনডি"],
    ["Kilitle", "Lock", "锁定", "लॉक", "Bloquear", "قفل", "Verrouiller", "লক"],
    ["Düzenle", "Edit", "编辑", "संपादित करें", "Editar", "تعديل", "Modifier", "সম্পাদনা"],
    ["Sürükle", "Drag", "拖动", "खींचें", "Arrastrar", "سحب", "Glisser", "টানুন"],
    ["Renk", "Color", "颜色", "रंग", "Color", "لون", "Couleur", "রঙ"],
    ["Mik", "Mic", "麦克", "माइक", "Micro", "ميك", "Micro", "মাইক"],
    ["Müzik ayarları", "Music settings", "音乐设置", "संगीत सेटिंग्स", "Ajustes de música", "إعدادات الموسيقى", "Paramètres musique", "সঙ্গীত সেটিংস"],
    ["Ses ayarları", "Sound settings", "声音设置", "ध्वनि सेटिंग्स", "Ajustes de sonido", "إعدادات الصوت", "Paramètres audio", "সাউন্ড সেটিংস"],
    ["Pil ayarları", "Battery settings", "电池设置", "बैटरी सेटिंग्स", "Ajustes de batería", "إعدادات البطارية", "Paramètres batterie", "ব্যাটারি সেটিংস"],
    ["Pano ayarları", "Clipboard settings", "剪贴板设置", "क्लिपबोर्ड सेटिंग्स", "Ajustes del portapapeles", "إعدادات الحافظة", "Paramètres presse-papiers", "ক্লিপবোর্ড সেটিংস"],
    ["Saat ayarları", "Clock settings", "时钟设置", "घड़ी सेटिंग्स", "Ajustes del reloj", "إعدادات الساعة", "Paramètres horloge", "ঘড়ি সেটিংস"],
    ["Hava ayarları", "Weather settings", "天气设置", "मौसम सेटिंग्स", "Ajustes del clima", "إعدادات الطقس", "Paramètres météo", "আবহাওয়া সেটিংস"],
    ["Sistem ayarları", "System settings", "系统设置", "सिस्टम सेटिंग्स", "Ajustes del sistema", "إعدادات النظام", "Paramètres système", "সিস্টেম সেটিংস"],
    ["Hızlı çark ayarları", "Quick wheel settings", "快捷轮盘设置", "क्विक व्हील सेटिंग्स", "Ajustes de ruleta rápida", "إعدادات العجلة السريعة", "Paramètres roue rapide", "কুইক হুইল সেটিংস"],
    ["Bu kaynak sabitlendi (kaldırmak için tıkla)", "This source is pinned (click to unpin)", "此音源已固定（点击取消）", "यह स्रोत पिन है (हटाने के लिए क्लिक करें)", "Fuente fijada (clic para soltar)", "هذا المصدر مثبت (انقر للإلغاء)", "Source épinglée (cliquer pour détacher)", "এই উৎস পিন করা (সরাতে ক্লিক করুন)"],
    ["Bu medya kaynağını sabitle", "Pin this media source", "固定此媒体源", "इस मीडिया स्रोत को पिन करें", "Fijar esta fuente multimedia", "تثبيت مصدر الوسائط هذا", "Épingler cette source média", "এই মিডিয়া উৎস পিন করুন"],
    ["Hızlı araçlar", "Quick tools", "快捷工具", "त्वरित उपकरण", "Herramientas rápidas", "أدوات سريعة", "Outils rapides", "দ্রুত টুলস"],
    ["Mikrofon", "Microphone", "麦克风", "माइक्रोफ़ोन", "Micrófono", "الميكروفون", "Microphone", "মাইক্রোফোন"],
    ["Rahatsız", "DND", "勿扰", "डीएनडी", "No molestar", "عدم الإزعاج", "NPD", "ডিএনডি"],
    ["Yukarı (↑)", "Up (↑)", "上 (↑)", "ऊपर (↑)", "Arriba (↑)", "أعلى (↑)", "Haut (↑)", "উপরে (↑)"],
    ["Sağ (→)", "Right (→)", "右 (→)", "दाएँ (→)", "Derecha (→)", "يمين (→)", "Droite (→)", "ডানে (→)"],
    ["Aşağı (↓)", "Down (↓)", "下 (↓)", "नीचे (↓)", "Abajo (↓)", "أسفل (↓)", "Bas (↓)", "নিচে (↓)"],
    ["Sol (←)", "Left (←)", "左 (←)", "बाएँ (←)", "Izquierda (←)", "يسار (←)", "Gauche (←)", "বামে (←)"],
    ["Bu yöne atanacak eylemi değiştirmek için tıkla", "Click to change the action for this direction", "点击更改此方向的操作", "इस दिशा की क्रिया बदलने के लिए क्लिक करें", "Clic para cambiar la acción de esta dirección", "انقر لتغيير إجراء هذا الاتجاه", "Cliquer pour changer l'action de cette direction", "এই দিকের কাজ বদলাতে ক্লিক করুন"],
    ["Müzik kontrolü", "Music control", "音乐控制", "संगीत नियंत्रण", "Control de música", "التحكم بالموسيقى", "Contrôle musique", "মিউজিক নিয়ন্ত্রণ"],
    ["Şarkı değişince bildir", "Notify on track change", "切歌时通知", "गाना बदलने पर सूचित करें", "Avisar al cambiar de canción", "تنبيه عند تغيير الأغنية", "Notifier au changement de titre", "গান বদলালে জানান"],
    ["Ses değişince gösterge aç", "Show indicator on volume change", "音量变化时显示指示条", "आवाज़ बदलने पर संकेतक दिखाएँ", "Mostrar indicador al cambiar el volumen", "إظهار المؤشر عند تغيير الصوت", "Afficher l'indicateur de volume", "ভলিউম বদলালে নির্দেশক দেখান"],
    ["Kopyalanan resimleri kaydet", "Save copied images", "保存复制的图片", "कॉपी की गई छवियाँ सहेजें", "Guardar imágenes copiadas", "حفظ الصور المنسوخة", "Enregistrer les images copiées", "কপি করা ছবি সংরক্ষণ করুন"],
    ["Geçmişi otomatik temizle", "Auto-clear history", "自动清理历史", "इतिहास स्वतः साफ़ करें", "Limpiar historial automáticamente", "تنظيف السجل تلقائيًا", "Nettoyer l'historique auto", "ইতিহাস স্বয়ংক্রিয়ভাবে মুছুন"],
    ["Oyun bitince düşük pili hatırlat", "Remind low battery after gaming", "游戏结束后提醒低电量", "गेम के बाद कम बैटरी याद दिलाएँ", "Recordar batería baja tras jugar", "تذكير البطارية المنخفضة بعد اللعب", "Rappeler batterie faible après le jeu", "গেমের পর কম ব্যাটারি মনে করান"],
    ["İnternet kesintilerini bildir", "Notify internet outages", "网络中断时通知", "इंटरनेट कटने पर सूचित करें", "Avisar cortes de internet", "تنبيه انقطاع الإنترنت", "Notifier les coupures internet", "ইন্টারনেট বিচ্ছিন্ন হলে জানান"],
    ["Caps / Num Lock göstergesi", "Caps / Num Lock indicator", "大小写/数字锁定指示", "कैप्स / नम लॉक संकेतक", "Indicador Caps / Num Lock", "مؤشر Caps / Num Lock", "Indicateur Verr. Maj / Num", "ক্যাপস / নাম লক নির্দেশক"],
    ["Tam ekranda gizle", "Hide in fullscreen", "全屏时隐藏", "पूर्ण स्क्रीन में छिपाएँ", "Ocultar en pantalla completa", "إخفاء في ملء الشاشة", "Masquer en plein écran", "পূর্ণ স্ক্রিনে লুকান"],
    ["Tam pencerede ince şerit", "Thin bar on maximized window", "窗口最大化时显示细条", "मैक्सिमाइज़ विंडो में पतली पट्टी", "Barra fina en ventana maximizada", "شريط رفيع عند تكبير النافذة", "Barre fine sur fenêtre agrandie", "বড় উইন্ডোতে সরু বার"],
    ["Yeni sürüm bildirimleri", "New version notifications", "新版本通知", "नए संस्करण की सूचनाएँ", "Avisos de nueva versión", "إشعارات الإصدار الجديد", "Notifications de mise à jour", "নতুন সংস্করণ বিজ্ঞপ্তি"],
    ["Boşta ada simgesini göster", "Show island icon when idle", "空闲时显示灵动岛图标", "खाली होने पर आइलैंड आइकन दिखाएँ", "Mostrar icono de isla en reposo", "إظهار أيقونة الجزيرة عند الخمول", "Afficher l'icône d'îlot au repos", "অবসরে আইল্যান্ড আইকন দেখান"],
    ["Kapalıyken tıklamayı alta geçir", "Click-through when closed", "收起时点击穿透", "बंद होने पर क्लिक नीचे भेजें", "Pasar clics al estar cerrado", "تمرير النقر عند الإغلاق", "Clic traversant lorsque fermé", "বন্ধ থাকলে ক্লিক নিচে পাঠান"],
    ["Cihaz pil tanılama dosyası oluştur", "Generate battery diagnostic file", "生成设备电池诊断文件", "बैटरी डायग्नोस्टिक फ़ाइल बनाएँ", "Generar archivo de diagnóstico de batería", "إنشاء ملف تشخيص البطارية", "Générer un fichier diagnostic batterie", "ব্যাটারি ডায়াগনস্টিক ফাইল তৈরি করুন"],
    ["Pilleri yenile", "Refresh batteries", "刷新电量", "बैटरी रीफ़्रेश करें", "Actualizar baterías", "تحديث البطاريات", "Actualiser les batteries", "ব্যাটারি রিফ্রেশ করুন"],
];

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn anahtarlar_tekil() {
        let mut g = std::collections::HashSet::new();
        for s in YAZILAR {
            assert!(g.insert(s[0]), "iki kez: {}", s[0]);
        }
    }

    #[test]
    fn yer_tutucular_her_dilde_var() {
        for s in YAZILAR {
            for k in ["{ad}", "{n}", "{s}", "{h}", "{r}", "{v}", "{f}", "{t}", "{en}", "{boy}"] {
                if s[0].contains(k) {
                    for (i, c) in s.iter().enumerate() {
                        assert!(c.contains(k), "{} sutun {i}: {k} yok", s[0]);
                    }
                }
            }
        }
    }
}

/// Saat kartindaki tarih: "11 Aralık Cuma", "Friday, December 11"...
pub fn tarih(gun: u32, ay: u32, haftagunu: u32) -> String {
    let (a, g) = (ay_adi(ay), gun_adi(haftagunu));
    match DILLER[su_an()].0 {
        "tr" => format!("{gun} {a} {g}"),
        "en" => format!("{g}, {a} {gun}"),
        "zh" => format!("{a}{gun}日 {g}"),
        "es" => format!("{g}, {gun} de {a}"),
        "fr" => format!("{g} {gun} {a}"),
        "ar" => format!("{g}، {gun} {a}"),
        _ => format!("{g}, {gun} {a}"),
    }
}

/// Takvim basligi: "Aralık 2026", "2026年12月"
pub fn ay_yil(ay: u32, yil: i32) -> String {
    match DILLER[su_an()].0 {
        "zh" => format!("{yil}年{}", ay_adi(ay)),
        "es" => format!("{} de {yil}", ay_adi(ay)),
        _ => format!("{} {yil}", ay_adi(ay)),
    }
}
