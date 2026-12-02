//! Banka cevabı (89/1 haciz ihbarnamesi cevabı): hangi belgede olduğu ve metninden sonuç çıkarma (28.11.2026; plan
//! `Desktop\süreçler\haciz talebi takibi.md`, "Banka cevapları").
//!
//! Cevaplar KEP ile gelir; UYAP evrak listesinde "89/1 Haciz İhbarnamesi Cevabı" satırı ve ekleri olarak görünür. Ek
//! adları bankaya göre değişir (15 bankada incelendi):
//!   • `.eml` + `.eyp` (İş Bankası, Ziraat, Halkbank, Yapı Kredi, Vakıfbank, ING …): cevap `.eyp` ekindedir; ana evrak
//!     yalnız KEP e-posta kabuğudur;
//!   • `.eml` + `.pdf` (Garanti, Akbank; TEB'de ayrıca `.eyp`): cevap `.pdf` ekindedir;
//!   • `.eml` + `.html` (QNB, Denizbank, Fibabanka, Burgan, HSBC, Kuveyt Türk, Odea, Enpara): cevap ana evraktadır.
//! Böylece cevap başına tek belge indirilir ([`cevap_belgesi`]).
//!
//! Metin ([`coz`]): bankalar serbest yazıyla cevap verir; sonuç birkaç kalıp cümleden anlaşılır. Kurallar temkinlidir:
//!   • önce OLUMLU kalıplara bakılır (hesap bulundu, haciz işlendi), çünkü hesap bulunan cevapta da "başkaca hak ve
//!     alacak bulunmamaktadır" gibi olumsuz cümleler geçer;
//!   • koşullu / açıklayıcı cümleler ("… olarak belirtilen hesaplarda", "var ise") sonuç sayılmaz;
//!   • "başkaca" ile sınırlanan olumsuzluk "yok" sayılmaz;
//!   • emin olunamayan cevap `belirsiz` kalır: program tahmin yürütmez, kullanıcı belgeyi açar.
//! Bazı banka PDF'lerinde "ti" bitişik harfi metne eksik çıkar ("getrilememiştr"); karşılaştırma "i" harfleri atılmış
//! iskelet üzerinde yapılır.

use std::sync::OnceLock;

use regex::Regex;
use serde_json::{json, Value};

use crate::icra_tebligat::tr_kucuk;

/// Cevabın sonucu.
#[derive(Debug, Clone, PartialEq)]
pub struct BankaCevabi {
    /// yok (hak / alacak yok; haciz uygulanamadı) | var (hesap / hak bulundu; haciz işlendi) | belirsiz
    pub sonuc: &'static str,
    /// Bildirilen hesap bakiyeleri (kuruş), metindeki sırayla. Yalnız bakiye olduğu açık olan tutarlar.
    pub tutarlar: Vec<i64>,
    /// Hesap üzerinde bizden önce haciz / takyidat / rehin olduğu bildirilmiş.
    pub onceki_haciz: bool,
    /// Sonucu belirleyen cümle (kullanıcıya gösterilir).
    pub dayanak: String,
}

impl BankaCevabi {
    pub fn json(&self) -> Value {
        json!({"sonuc": self.sonuc, "tutarlar": self.tutarlar, "onceki_haciz": self.onceki_haciz, "dayanak": self.dayanak})
    }

    pub fn jsondan(v: &Value) -> Self {
        BankaCevabi {
            sonuc: ["yok", "var"].into_iter().find(|x| Some(*x) == v.get("sonuc").and_then(Value::as_str)).unwrap_or("belirsiz"),
            tutarlar: v.get("tutarlar").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default(),
            onceki_haciz: v.get("onceki_haciz").and_then(Value::as_bool).unwrap_or(false),
            dayanak: v.get("dayanak").and_then(Value::as_str).unwrap_or("").to_string(),
        }
    }
}

/// Cevabı taşıyan belge, ek adlarına göre: `Some(i)` → i. ek indirilir; `None` → ana evrak. Önce doğrudan PDF eki,
/// sonra `.eyp` paketi; yalnız e-posta (`.eml`) ve HTML gövdesi (`.html`) varsa cevap ana evraktadır.
pub fn cevap_belgesi(ek_adlari: &[&str]) -> Option<usize> {
    let uzanti = |a: &str| tr_kucuk(a.trim()).rsplit('.').next().unwrap_or("").to_string();
    let bul = |u: &str| ek_adlari.iter().position(|a| a.contains('.') && uzanti(a) == u);
    bul("pdf").or_else(|| bul("eyp"))
}

/// Karşılaştırma iskeleti: küçük harf, Türkçe harfler sade, "i" harfleri ve noktalama atılmış, boşluklar tek.
fn iskelet(s: &str) -> String {
    let k: String = tr_kucuk(s)
        .chars()
        .map(|c| match c {
            'â' => 'a',
            'î' => 'i',
            'û' => 'u',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .filter(|c| *c != 'i')
        .collect();
    k.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Kalıp (düz yazılmış, Türkçe harfsiz regex) → iskelet üzerinde çalışan regex ("i" harfleri atılır).
fn kalip(desen: &str) -> Regex {
    Regex::new(&desen.replace('i', "")).expect("banka cevabı kalıbı")
}

struct Kaliplar {
    olumlu: Vec<Regex>,
    olumsuz: Vec<Regex>,
    kosullu: Regex,
    onceki: Regex,
    tablo_basligi: Regex,
    tablo_yok: Regex,
    tablo_tutar: Regex,
}

fn kaliplar() -> &'static Kaliplar {
    static K: OnceLock<Kaliplar> = OnceLock::new();
    K.get_or_init(|| Kaliplar {
        olumlu: [
            r"haciz serhi islenmistir",
            r"hacziniz .{0,140}islenmistir",
            r"bakiyeli hesab\w* tespit edilmistir",
            r"hesapta .{0,60}(tl|try) bulunmaktadir",
            r"haczedilen hak ve alacagi uzerine",
        ]
        .iter()
        .map(|d| kalip(d))
        .collect(),
        olumsuz: [
            r"hak ve alacag\w* yoktur",
            r"rastlan(il)?(a)?ma(mistir|digindan|masi sebebi|si sebebi)",
            r"alaca\w+ bulunmadigi (tespit|belirlen)",
            r"tatbik imkaninin bulunmadigini",
            r"tatbik edilememistir|tatbik edilemedigi|uygulanamamistir|yerine getirilememistir|islenememistir",
        ]
        .iter()
        .map(|d| kalip(d))
        .collect(),
        // Açıklayıcı / koşullu cümleler: sonuç bildirmez.
        kosullu: kalip(r"olarak belirtilen|var ise|bulunmakta ise|olup olmadigi|halinde|durumunda|rastlan(il)?mayan"),
        onceki: kalip(r"daha onceden hacizler bulunmaktadir|takyidat kayitlari mevcuttur|takyidatlardan sonra gelmek uzere|islenen baskaca kayitlar|onceki tarihli haciz"),
        tablo_basligi: kalip(r"dogrudan haczedilen tutar"),
        tablo_yok: kalip(r"\byok yok\b"),
        tablo_tutar: kalip(r"\b\d+ (tl|try)\b"),
    })
}

/// "1.234,56" / "1234.56" / "12" → kuruş. Son ayırıcıdan sonra iki hane varsa ondalıktır, üç hane varsa binlik.
pub fn tutar_coz(s: &str) -> Option<i64> {
    let s = s.trim().trim_end_matches(['.', ',']);
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') || !s.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let son = s.rfind(['.', ',']);
    let (tam, kesir) = match son {
        Some(i) if s.len() - i - 1 <= 2 => (&s[..i], &s[i + 1..]),
        _ => (s, ""),
    };
    let tam: String = tam.chars().filter(char::is_ascii_digit).collect();
    let lira: i64 = if tam.is_empty() { 0 } else { tam.parse().ok()? };
    let kurus: i64 = match kesir.len() {
        0 => 0,
        1 => kesir.parse::<i64>().ok()? * 10,
        _ => kesir.parse().ok()?,
    };
    lira.checked_mul(100)?.checked_add(kurus)
}

/// Metni cümlelere böler (nokta / noktalı virgül + boşluk). Kısaltmalarda fazladan bölünmesi zararsızdır: kalıplar
/// cümle içinde nokta içermez.
fn cumleler(metin: &str) -> Vec<String> {
    let duz = metin.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    let mut bas = 0;
    let b = duz.as_bytes();
    for i in 0..b.len() {
        if (b[i] == b'.' || b[i] == b';') && b.get(i + 1) == Some(&b' ') {
            out.push(duz[bas..=i].trim().to_string());
            bas = i + 1;
        }
    }
    if bas < duz.len() {
        out.push(duz[bas..].trim().to_string());
    }
    out.retain(|c| !c.is_empty());
    out
}

/// Bakiye olduğu açık olan tutarlar: "… TL bakiyeli", "hesapta … TL bulunmaktadır", "Vadesiz … TL".
fn bakiyeler(metin: &str) -> Vec<i64> {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| {
        Regex::new(r"(?:hesapta\s+([0-9][0-9.,]*)\s*(?:tl|try)\s+bulun|([0-9][0-9.,]*)\s*(?:tl|try)\s+bakiyeli|(?:vadesiz|vadeli|katilma|mevduat)\s+([0-9][0-9.,]*)\s*(?:tl|try))").unwrap()
    });
    let k = tr_kucuk(&metin.split_whitespace().collect::<Vec<_>>().join(" "));
    r.captures_iter(&k).filter_map(|m| m.get(1).or(m.get(2)).or(m.get(3))).filter_map(|x| tutar_coz(x.as_str())).collect()
}

/// Banka cevabının metninden sonuç.
pub fn coz(metin: &str) -> BankaCevabi {
    let k = kaliplar();
    let kirp = |c: &str| c.chars().take(300).collect::<String>();
    let cumle_listesi = cumleler(metin);
    let iskeletler: Vec<String> = cumle_listesi.iter().map(|c| iskelet(c)).collect();
    let onceki_haciz = iskeletler.iter().any(|s| k.onceki.is_match(s) && !k.kosullu.is_match(s));
    // 1) Olumlu: hesap bulundu / haciz işlendi (koşullu cümleler hariç).
    for (c, s) in cumle_listesi.iter().zip(&iskeletler) {
        if !k.kosullu.is_match(s) && k.olumlu.iter().any(|r| r.is_match(s)) {
            return BankaCevabi { sonuc: "var", tutarlar: bakiyeler(metin), onceki_haciz, dayanak: kirp(c) };
        }
    }
    // 2) Hesap tablosu (TEB biçimi): başlıktan sonraki satır "YOK YOK" ise hesap yok; değilse emin olunamaz.
    let tum = iskelet(metin);
    if let Some(m) = k.tablo_basligi.find_iter(&tum).last() {
        let satir = &tum[m.end()..];
        if k.tablo_yok.is_match(satir) && !k.tablo_tutar.is_match(satir) {
            return BankaCevabi { sonuc: "yok", tutarlar: Vec::new(), onceki_haciz: false, dayanak: "Hesap tablosu: hesap, hak ve alacak yok.".into() };
        }
        return BankaCevabi { sonuc: "belirsiz", tutarlar: Vec::new(), onceki_haciz, dayanak: "Hesap tablosu var; belgeyi açın.".into() };
    }
    // 3) Olumsuz: hak / alacak yok; haciz uygulanamadı ("başkaca" ile sınırlanan ve koşullu cümleler hariç).
    for (c, s) in cumle_listesi.iter().zip(&iskeletler) {
        if k.kosullu.is_match(s) {
            continue;
        }
        if let Some(m) = k.olumsuz.iter().filter_map(|r| r.find(s)).min_by_key(|m| m.start()) {
            if !s[..m.start()].contains("baskaca") {
                return BankaCevabi { sonuc: "yok", tutarlar: Vec::new(), onceki_haciz: false, dayanak: kirp(c) };
            }
        }
    }
    BankaCevabi { sonuc: "belirsiz", tutarlar: Vec::new(), onceki_haciz, dayanak: String::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hangi_belge() {
        // İş Bankası, Ziraat …: eyp; Garanti / Akbank: pdf; TEB: pdf (eyp de var); QNB …: ana evrak.
        assert_eq!(cevap_belgesi(&["HCZ26-3600888_EYP.eyp", "gelen_kep_gönderisi.eml"]), Some(0));
        assert_eq!(cevap_belgesi(&["0999_040510759.pdf", "(1)dosyaBilgileriV2.xml", "gelen_kep_gönderisi.eml"]), Some(0));
        assert_eq!(cevap_belgesi(&["34754667.eyp", "cevap.PDF", "gelen_kep_gönderisi.eml"]), Some(1));
        assert_eq!(cevap_belgesi(&["E-Posta Yazısı.html", "gelen_kep_gönderisi.eml"]), None);
        assert_eq!(cevap_belgesi(&[]), None);
    }

    #[test]
    fn tutarlar() {
        assert_eq!((tutar_coz("1.234,56"), tutar_coz("1234.56"), tutar_coz("12"), tutar_coz("0,5")), (Some(123_456), Some(123_456), Some(1_200), Some(50)));
        assert_eq!((tutar_coz("1.234"), tutar_coz("12.345.678,90"), tutar_coz("56,45.")), (Some(123_400), Some(1_234_567_890), Some(5_645)));
        assert_eq!((tutar_coz(""), tutar_coz("TL"), tutar_coz(",5a")), (None, None, None));
    }

    /// Kalıplar gerçek cevaplardan (28.11.2026, 15 banka); adlar ve numaralar değiştirildi.
    #[test]
    fn hak_alacak_yok() {
        let ornekler = [
            "İlgide kayıtlı haciz ihbarnameniz gereği Bankamız kayıtları incelenmiştir. Borçlunun/Borçluların Bankamız nezdinde herhangi bir hak ve alacağı yoktur. Bankamızın doğacak hak ve alacakları takip hususunda herhangi bir yükümlülüğü yoktur.",
            "12345678901/ TCKN/VKN no.'lu Takip borçlusu adına Bankamız Genel Müdürlüğü ve tüm Şubelerimiz nezdinde gerekli araştırma yapılmış olup, adı geçen borçlu/borçluların herhangi bir alacağına rastlanılmamıştır. Bu nedenle hacziniz tatbik edilememiştir.",
            "ÖRNEK TİCARET LTD. ŞTİ.'ın; Herhangi bir hesap, hak ve alacağının bulunmadığı tespit edilmiş olduğundan haciz talebinizin tatbik edilemediği hususu ile ilgili kanun hükümleri gereğince itiraz ederiz.",
            "hesaplarına haciz şerhi işlenmesi kararı verdiğiniz borçlunun/borçluların yazınızın tebellüğ tarihi itibariyle Bankamız nezdinde hak ya da alacaklarının bulunmadığı belirlenmiştir. Bu nedenle itiraz ediyoruz.",
            // "ti" bitişik harfi metne eksik çıkmış PDF.
            "Dosyanız/Daireniz borçlusunun/borçlularının Şubelerimiz nezdinde herhangi bir hak ve alacağına rastlanılmadığından haciz talebiniz yerine getrilememiştr. Ayrıca, haciz kararları borçlunun üçüncü şahıs nezdinde bilinen alacak üzerine uygulanır.",
            "ÖRNEK TİCARET LTD. ŞTİ. adına kayıtlı mevcut hak ve alacağa rastlanılmaması sebebi ile haciz kararınız uygulanamamıştır. İtirazımızı bilgilerinize rica ederiz.",
            "İcra ve İflas Kanunu’nun 89. Maddesi gereğince yapılan araştırma sonucunda borçlu/borçlular adına hak ve alacak kaydına rastlanılamadığından haciz şerhiniz işlenememiştir. Diğer taraftan, gelecekte doğacak alacaklar üzerine haciz tatbiki mümkün bulunmamaktadır.",
            "Haciz ihbarnameniz nedeniyle Bankamız nezdinde yapılan araştırma sonucunda, dosyanız borçlusu/borçlularının herhangi bir hak ve alacağına rastlanılmamıştır. Bu nedenle haciz ihbarnamenize itiraz ettiğimizi ve haciz tatbik imkânının bulunmadığını, arz ederiz.",
        ];
        for o in ornekler {
            let c = coz(o);
            assert_eq!((c.sonuc, c.tutarlar.len(), c.onceki_haciz), ("yok", 0, false), "{o}");
            assert!(!c.dayanak.is_empty() && o.contains(c.dayanak.trim_end_matches('.').split(',').next().unwrap()), "{}", c.dayanak);
        }
    }

    #[test]
    fn hesap_var() {
        // Akbank biçimi: hesapta tutar, önceki hacizler, haciz şerhi işlendi; ardından "başkaca … bulunmamaktadır".
        let c = coz("Yukarıda dosya no.su yazılı haciz bildiriminiz tebliğ edilmiş olup, yapılan araştırma sonucu, ÖRNEK BORÇLU'a ait Merkez Şubemizde bulunan 1234567 nolu hesapta 56.45 TL bulunmaktadır. Mezkur meblağlar üzerinde daha önceden hacizler bulunmaktadır. Sözkonusu takyidatlardan sonra gelmek üzere mezkur meblağlar üzerine Müdürlüğünüz adına haciz şerhi işlenmiştir. Borçluya ait Bankamız nezdinde başkaca hak ve alacak bulunmamaktadır.");
        assert_eq!((c.sonuc, c.tutarlar.clone(), c.onceki_haciz), ("var", vec![5_645], true), "{c:?}");
        assert!(c.dayanak.contains("56.45 TL bulunmaktadır"));
        // Yapı Kredi biçimi: hesap numarasının ardındaki "TL" tutar sayılmaz; bakiye "… TL bakiyeli".
        let c = coz("İlgide kayıtlı yazınızda adı geçen ÖRNEK BORÇLU adına 1. MERKEZ ŞUBESİ nezdinde 12345678 TL numaralı 0 TL bakiyeli hesabı tespit edilmiştir. Bu hesap üzerinde yasal takyidat kayıtları mevcuttur. Hacziniz iş bu yasal takyidatlardan sonra gelmek üzere ilgili hesap üzerine kayıtlarımıza işlenmiştir.");
        assert_eq!((c.sonuc, c.tutarlar.clone(), c.onceki_haciz), ("var", vec![0], true), "{c:?}");
        // Halkbank biçimi: "başkaca … rastlanmamıştır" olumsuz sayılmaz; hesap tablosu.
        let c = coz("Borçlu/Borçlular adına başkaca hak ve alacak kaydına rastlanmamıştır. Ancak borçlunun haczedilen hak ve alacağı üzerine işlenen başkaca kayıtlar da bulunmaktadır. Kimlik Ad Soyad/Unvan Hesap No Hesap Tür Bakiye Döviz Kod Bşk.Hcz/Tedb/İflas. Banka Rehni 12345678901 ÖRNEK BORÇLU 123- 12345678 Vadesiz 150.75 TL Var Yok 12345678901 ÖRNEK BORÇLU 1234- 12345678 Vadesiz 1.250,00 TL Var Yok");
        assert_eq!((c.sonuc, c.tutarlar.clone(), c.onceki_haciz), ("var", vec![15_075, 125_000], true), "{c:?}");
    }

    #[test]
    fn belirsiz_kalanlar() {
        // Açıklayıcı / koşullu cümleler sonuç bildirmez (Kuveyt Türk'ün dipnotları).
        let c = coz("Banka rehin alacağı “VAR” olarak belirtilen hesaplarda borçlunun Bankamıza da borç ve riskleri bulunduğundan, söz konusu tutarlar üzerine Bankamızın rehin haklarından sonra hüküm ifade etmek üzere hacziniz işlenmiştir. Hesap ve/veya hak ve/veya alacak kaydına rastlanmayan borçlu/borçlular bakımından haciz taleplerine kısmen/tamamen itiraz ederiz.");
        assert_eq!((c.sonuc, c.dayanak.as_str()), ("belirsiz", ""));
        // TEB tablosu: satır "YOK YOK" ise hesap yok; rakamlı satırda emin olunamaz.
        let teb = "doğrudan haczedilen bir bakiye var ise tutarı aşağıdaki tabloda açıklanmıştır. Tckn No/VKN Takip Borçlusu Şube Adı Hesap No Hesap Türü Hesap Bakiyesi Para Cinsi / Türü TL. Karşılığı Önce Gelen Haciz Doğrudan Haczedilen Tutar Doğrudan Haczedilen Tutar Alanı Cinsi/Türü 12345678901 ÖRNEK BORÇLU";
        assert_eq!(coz(&format!("{teb} YOK YOK - YOK - - - - Saygılarımızla")).sonuc, "yok");
        assert_eq!(coz(&format!("{teb} MERKEZ 1234567 Vadesiz 250 TL TL 250 TL YOK 250 TL")).sonuc, "belirsiz");
        // Tanınmayan metin ve boş metin.
        assert_eq!(coz("Yazınız ilgili birimimize iletilmiştir.").sonuc, "belirsiz");
        assert_eq!(coz("").sonuc, "belirsiz");
    }

    /// Gerçek cevap metinleriyle elle sınama (metinler depoya girmez; klasördeki her .txt bir cevabın düz metni):
    /// `CU_ORNEK_METIN=<klasör> cargo test --lib banka_cevabi::tests::gercek_ornekler -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_ornekler() {
        let klasor = std::env::var("CU_ORNEK_METIN").expect("CU_ORNEK_METIN verilmeli");
        let mut yollar: Vec<_> = std::fs::read_dir(&klasor).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|u| u == "txt")).collect();
        yollar.sort();
        for p in yollar {
            let c = coz(&std::fs::read_to_string(&p).unwrap());
            println!("{:<34} {:<9} tutar sayısı {} | önceki haciz {} | dayanak {} karakter", p.file_stem().unwrap().to_string_lossy(), c.sonuc, c.tutarlar.len(), c.onceki_haciz, c.dayanak.chars().count());
        }
    }
}
