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
    ["Pil yüzdelerini sağ altta göster", "Show battery levels in the taskbar", "在任务栏显示电量", "टास्कबार में बैटरी स्तर दिखाएँ", "Mostrar baterías en la barra de tareas", "إظهار مستويات البطارية في شريط المهام", "Afficher les batteries dans la barre des tâches", "টাস্কবারে ব্যাটারির মাত্রা দেখান"],
    ["Pil bildirimleri", "Battery notifications", "电池通知", "बैटरी सूचनाएँ", "Avisos de batería", "إشعارات البطارية", "Notifications de batterie", "ব্যাটারি বিজ্ঞপ্তি"],
    ["Şarkı değişince göster", "Show when the song changes", "切歌时显示", "गाना बदलने पर दिखाएँ", "Mostrar al cambiar de canción", "إظهار عند تغيير الأغنية", "Afficher au changement de titre", "গান বদলালে দেখান"],
    ["Boştayken simge", "Icon when idle", "空闲时显示图标", "निष्क्रिय होने पर आइकन", "Icono en reposo", "أيقونة عند الخمول", "Icône au repos", "নিষ্ক্রিয় অবস্থায় আইকন"],
    ["Oyunda gizle", "Hide in games", "游戏时隐藏", "गेम में छिपाएँ", "Ocultar en juegos", "إخفاء أثناء اللعب", "Masquer en jeu", "গেমে লুকান"],
    ["Başlangıçta çalış", "Start with Windows", "开机启动", "Windows के साथ शुरू करें", "Iniciar con Windows", "التشغيل مع Windows", "Lancer au démarrage", "Windows-এর সাথে চালু করুন"],
    ["Maç bitince şarj hatırlat", "Remind to charge after a game", "游戏结束后提醒充电", "गेम के बाद चार्ज याद दिलाएँ", "Recordar cargar tras jugar", "تذكير بالشحن بعد اللعب", "Rappel de recharge après une partie", "গেমের পরে চার্জের কথা মনে করান"],
    ["Süre dolunca oyunda da göster", "Show timer alerts in games too", "游戏中也显示计时提醒", "गेम में भी टाइमर अलर्ट दिखाएँ", "Avisos del temporizador también en juegos", "إظهار تنبيه المؤقت أثناء اللعب أيضًا", "Alertes du minuteur aussi en jeu", "গেমেও টাইমারের সতর্কতা দেখান"],
    ["Sekmeler", "Tabs", "标签页", "टैब", "Pestañas", "علامات التبويب", "Onglets", "ট্যাব"],
    ["Kapalı", "Off", "关闭", "बंद", "Desactivado", "إيقاف", "Désactivé", "বন্ধ"],
    ["Adayı göster", "Show the island", "显示灵动岛", "आइलैंड दिखाएँ", "Mostrar la isla", "إظهار الجزيرة", "Afficher l'îlot", "আইল্যান্ড দেখান"],
    ["Pilleri şimdi oku", "Read batteries now", "立即读取电量", "बैटरी अभी पढ़ें", "Leer baterías ahora", "قراءة البطاريات الآن", "Lire les batteries", "এখনই ব্যাটারি পড়ুন"],
    ["Çıkış", "Exit", "退出", "बाहर निकलें", "Salir", "خروج", "Quitter", "প্রস্থান"],
    ["Dil", "Language", "语言", "भाषा", "Idioma", "اللغة", "Langue", "ভাষা"],
    ["Sistem dili", "System language", "系统语言", "सिस्टम भाषा", "Idioma del sistema", "لغة النظام", "Langue du système", "সিস্টেমের ভাষা"],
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
            for k in ["{ad}", "{n}", "{s}", "{h}", "{r}"] {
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
