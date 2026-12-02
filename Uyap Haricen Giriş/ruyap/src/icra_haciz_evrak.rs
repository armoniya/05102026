//! Haciz zincirinin evrak listesinden okunması: liste çözümleyici (28.11.2026; plan `Desktop\süreçler\haciz talebi
//! takibi.md`, 1. aşama). Belge indirmez; yalnız evrak listesinin satırlarını (tür, açıklama, ek adları) yorumlar.
//!
//! UYAP'taki sıra: avukat portalından **haciz talebi** → icra dairesinin **tensip zaptı** (kabul / ret) → haczin türüne
//! göre **işlem evrakı** → varsa **cevap**. Listeden okunanlar (6 dosyanın gerçek listesiyle doğrulandı):
//!   • "Avukat Portal Haciz Talebi": açıklama = kalem adları ("Araç Haczi Talebi, Banka Haczi Talebi, ");
//!   • "Tensip zaptı": açıklama = karar ("Karar/Kabul", "Karar/ Red", "Karar/ Kısmen Kabul", "Karar/ Resen"); ekinin
//!     adı ilişkili talebi söyler ("Kararla İlişkili Tensip - Genel Haciz Talebi-Araç Haczi Talebi, Banka Haczi
//!     Talebi, "). DİKKAT: "Genel Haciz Talebi" bütün portal taleplerinin ortak adıdır; kesinleştirme ve tebligat
//!     taleplerinin tensibinde de geçer ("…Genel Haciz Talebi-Takibin Kesinleşmesi"). Haciz tensibi, ayrıntısında
//!     haciz kalemi yazandır (7 dosyanın gerçek listesinde 101 tensibin 26'sı haciz dışı talebe aitti);
//!   • işlem ve cevap evrakları türlerinden tanınır ([`siniflandir`]); banka cevabının açıklamasındaki "mersule id"
//!     tebligatın barkodudur.
//!
//! Tensip ile talep SIRAYA GÖRE eşlenmez: bir dosyada 30.05'te banka, 31.05'te araç talebi gönderilmiş, 02.06'daki ret
//! banka talebine aitti. Eşleşme tensibin ekindeki kalem kümesiyle yapılır ([`talepleri_esle`]). Ekinde kalem
//! yazmayan tensip eşlenmez (belgesi okununca, karar metnindeki "… tarihli talep" ile bağlanır: 2. aşama).

use chrono::NaiveDateTime;

use crate::icra_tebligat::{tr_kucuk, tur_anahtar};

/// Haciz kalemleri (varlık türleri): (kod, ad).
pub const KALEMLER: [(&str, &str); 9] = [
    ("arac", "Araç"),
    ("tasinmaz", "Taşınmaz"),
    ("banka", "Banka"),
    ("maas", "Maaş"),
    ("alacak", "Alacaklı olduğu dosya"),
    ("sgk", "SGK"),
    ("posta_ceki", "Posta çeki"),
    ("tasinir", "Taşınır"),
    ("ihbarname_89_2", "89/2 ihbarname"),
];

/// Kalem adı (talebin açıklamasında ya da tensibin ekinde geçtiği gibi) → kalem kodu. Yalnız bilinen adlar tanınır:
/// başka taleplerin adları ("… PTT aracılığıyla …", "Banka hesabına aktarılması") kalem sanılmamalıdır.
pub fn kalem_kodu(ad: &str) -> Option<&'static str> {
    let k = tr_kucuk(ad);
    let gecer = |parcalar: &[&str]| parcalar.iter().any(|p| k.contains(p));
    Some(if gecer(&["arac haczi"]) {
        "arac"
    } else if gecer(&["gayrimenkul haczi", "tasinmaz haczi"]) {
        "tasinmaz"
    } else if gecer(&["banka haczi"]) {
        "banka"
    } else if gecer(&["maas haczi"]) {
        "maas"
    } else if gecer(&["alacakli oldugu dosya"]) {
        "alacak"
    } else if gecer(&["sgk mosip", "sgk mossip", "sgk haczi"]) {
        "sgk"
    } else if gecer(&["posta ceki haczi"]) {
        "posta_ceki"
    } else if gecer(&["tasinir haciz", "tasinir haczi"]) {
        "tasinir"
    } else if gecer(&["89-2", "89/2"]) {
        "ihbarname_89_2"
    } else {
        return None;
    })
}

/// "Araç Haczi Talebi, Banka Haczi Talebi, " → ["arac", "banka"]. Tanınmayan kalem "diger" olarak korunur (talep
/// eksik görünmesin); yinelenen kalem bir kez yazılır.
pub fn kalemler(aciklama: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for ad in aciklama.split(',').map(str::trim).filter(|a| !a.is_empty()) {
        let kod = kalem_kodu(ad).unwrap_or("diger");
        if !out.contains(&kod) {
            out.push(kod);
        }
    }
    out
}

/// Evrak satırının haciz zincirindeki yeri.
#[derive(Debug, Clone, PartialEq)]
pub enum Sinif {
    /// Avukat portalından gönderilen haciz talebi.
    Talep { kalemler: Vec<&'static str> },
    /// Eski tür haciz talebi: kalemleri listede yazmaz; yalnız "talep var" (kullanıcı kararı 1).
    EskiTalep { kalem: Option<&'static str> },
    /// Tensip zaptı. `karar`: kabul | ret | kismen | resen | belirsiz. `talep_turu` ve `ayrinti`: ekinde yazan ilişkili
    /// talep ("Genel Haciz Talebi" + "Araç Haczi Talebi, …" ya da "Takibin Kesinleşmesi"; ek yoksa boş). `haciz`:
    /// haciz talebine ilişkin mi (ayrıntısında haciz kalemi var; ayrıntı yazmıyorsa bilinemez, haciz sayılıp eşlenemeyen
    /// olarak bildirilir).
    Tensip { karar: &'static str, talep_turu: String, ayrinti: String, kalemler: Vec<&'static str>, haciz: bool },
    /// Haciz işlem evrakı ya da cevabı. `adim`: islem | cevap | kaldirma | kaldirma_cevap | ekleme_kaldirma (araçta
    /// ekleme ile kaldırma aynı türdür; metninden ayrılır) | belirsiz. `barkod`: banka cevabının bağlı olduğu tebligat.
    Islem { kalem: &'static str, adim: &'static str, barkod: Option<String> },
}

/// Tensip açıklamasındaki karar.
pub fn karar_kodu(aciklama: &str) -> &'static str {
    let k = tr_kucuk(aciklama);
    let k = k.split('/').nth(1).unwrap_or("").trim();
    if k.starts_with("kismen") {
        "kismen"
    } else if k.starts_with("kabul") {
        "kabul"
    } else if k.starts_with("red") || k.starts_with("ret") {
        "ret"
    } else if k.starts_with("resen") {
        "resen"
    } else {
        "belirsiz"
    }
}

/// Tensibin ek adından ilişkili talep: (talep türü, ayrıntı, haciz kalemleri). Ek "Kararla İlişkili Tensip" ile
/// başlamalı. Ayrıntıda hiç haciz kalemi yoksa (kesinleştirme, tebligat … talepleri) kalem listesi boştur.
pub fn tensip_eki(ek_adi: &str) -> Option<(String, String, Vec<&'static str>)> {
    const ON_EK: &str = "kararla iliskili tensip";
    let ad = ek_adi.trim();
    if !tr_kucuk(ad).starts_with(ON_EK) {
        return None;
    }
    let kalan: String = ad.chars().skip(ON_EK.chars().count()).collect();
    let kalan = kalan.trim().trim_start_matches('-').trim();
    let (tur, ayrinti) = match kalan.split_once('-') {
        Some((t, a)) => (t.trim(), a.trim()),
        None => (kalan, ""),
    };
    let taninan = ayrinti.split(',').any(|a| kalem_kodu(a).is_some());
    Some((tur.to_string(), ayrinti.trim_end_matches(',').trim().to_string(), if taninan { kalemler(ayrinti) } else { Vec::new() }))
}

fn barkod(aciklama: &str) -> Option<String> {
    let k = tr_kucuk(aciklama);
    let i = k.find("mersule id")?;
    let rakam: String = k[i + "mersule id".len()..].chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
    (rakam.len() >= 8).then_some(rakam)
}

/// Evrak satırını sınıflar; haciz zinciriyle ilgisi yoksa `None`.
pub fn siniflandir(tur: &str, aciklama: &str, ekler: &[String]) -> Option<Sinif> {
    let t = tur_anahtar(tur);
    let islem = |kalem: &'static str, adim: &'static str| Some(Sinif::Islem { kalem, adim, barkod: None });
    match t.as_str() {
        "avukat portal haciz talebi" => Some(Sinif::Talep { kalemler: kalemler(aciklama) }),
        "tensip zapti" => {
            let (talep_turu, ayrinti, kalemler) = ekler.iter().find_map(|e| tensip_eki(e)).unwrap_or_default();
            let k = tr_kucuk(&talep_turu);
            let haciz = k.contains("haciz talebi") && !k.contains("kaldirma") && (!kalemler.is_empty() || ayrinti.is_empty());
            Some(Sinif::Tensip { karar: karar_kodu(aciklama), talep_turu, ayrinti, kalemler, haciz })
        }
        "genel haciz talebi" => Some(Sinif::EskiTalep { kalem: None }),
        "maas haczi talebi" => Some(Sinif::EskiTalep { kalem: Some("maas") }),
        "89/1 gonderilmesi talebi" => Some(Sinif::EskiTalep { kalem: Some("banka") }),
        "dosya alacagina haciz talebi" => Some(Sinif::EskiTalep { kalem: Some("alacak") }),
        "tasit mahrumiyet ekleme/kaldirma evraki" => islem("arac", "ekleme_kaldirma"),
        "tasinmaz serh ekleme yazisi" => islem("tasinmaz", "islem"),
        "tasinmaz serh ekleme cevap evraki" => islem("tasinmaz", "cevap"),
        "tasinmaz serh kaldirma yazisi" => islem("tasinmaz", "kaldirma"),
        "tasinmaz serh kaldirma cevap evraki" => islem("tasinmaz", "kaldirma_cevap"),
        // DİKKAT: "İcra Daireleri Haciz Tebliğ Yazısı" yalnız bankaya yazılmaz: posta çeki haczinde de (muhatap PTT) aynı
        // gün bu türde evrak oluşur (canlı 29.11.2026). Kalem, eşleşen talebin kaleminden ya da yazının muhatabından
        // kesinleşir; tür adı tek başına "banka" varsayımıdır.
        "icra daireleri haciz teblig yazisi" | "icra daireleri banka haciz yazisi" => islem("banka", "islem"),
        "89/1 haciz ihbarnamesi cevabi" | "bankadan gelen cevap yazisi" => Some(Sinif::Islem { kalem: "banka", adim: "cevap", barkod: barkod(aciklama) }),
        "haciz karar yazisi" => islem("maas", "islem"),
        "maas bilgisi evraki" => islem("maas", "cevap"),
        "dosya alacagina haciz ekleme evraki" => islem("alacak", "islem"),
        "dosya alacagina haciz silme evraki" => islem("alacak", "kaldirma"),
        "sgk haciz ekleme raporu" => islem("sgk", "islem"),
        // "PTT Posta Çek" haciz işlemi DEĞİL, dairenin posta çeki SORGU sonucudur (canlı 29.11.2026: tek sayfalık PDF,
        // "PTT üzerinden yapılan sorgulama sonucuna göre: Posta Çeki Hesabı …"; öteki sorgu raporlarıyla aynı gün üretilir).
        // Posta çeki haczinin yazısı "İcra Dairesi Genel Yazı" türündedir (PTT'ye; metninde "posta çeki hesabı … haczi");
        // tür adından tanınamaz; kabul tensibinden sonraki ilk genel yazı aday olur, metniyle kesinleşir (henüz yazılmadı).
        _ => None,
    }
}

/// Eşleme için evrak satırı.
#[derive(Debug, Clone)]
pub struct Evrak {
    pub no: i32,
    pub tarih: Option<NaiveDateTime>,
    pub tur: String,
    pub aciklama: String,
    pub ekler: Vec<String>,
}

/// Bir portal haciz talebinin karar durumu.
#[derive(Debug, Clone, PartialEq)]
pub struct TalepDurumu {
    pub talep_no: i32,
    pub talep_tarihi: Option<NaiveDateTime>,
    pub kalemler: Vec<&'static str>,
    /// Eşleşen tensip zaptı (yoksa karar bekleniyor).
    pub tensip_no: Option<i32>,
    pub karar: Option<&'static str>,
    pub karar_tarihi: Option<NaiveDateTime>,
}

fn ayni_kume(a: &[&'static str], b: &[&'static str]) -> bool {
    a.len() == b.len() && a.iter().all(|x| b.contains(x))
}

/// Portal haciz taleplerini tensip zabıtlarıyla eşler. Tensip, ekindeki kalem kümesi aynı olan ve kendisinden önce
/// (aynı gün dahil) gönderilmiş, henüz kararı olmayan EN ESKİ talebe bağlanır. Ekinde kalem yazmayan tensip
/// eşlenmez. Döner: talepler (evrak sırasıyla) ve eşlenemeyen haciz tensiplerinin evrak numaraları.
pub fn talepleri_esle(evraklar: &[Evrak]) -> (Vec<TalepDurumu>, Vec<i32>) {
    let mut sirali: Vec<&Evrak> = evraklar.iter().collect();
    sirali.sort_by_key(|e| (e.tarih, e.no));
    let mut talepler: Vec<TalepDurumu> = Vec::new();
    let mut eslesmeyen: Vec<i32> = Vec::new();
    for e in sirali {
        match siniflandir(&e.tur, &e.aciklama, &e.ekler) {
            Some(Sinif::Talep { kalemler }) => {
                talepler.push(TalepDurumu { talep_no: e.no, talep_tarihi: e.tarih, kalemler, tensip_no: None, karar: None, karar_tarihi: None })
            }
            Some(Sinif::Tensip { karar, kalemler, haciz: true, .. }) => {
                // Zamanı bilinmeyen satır sıralamada başa düşer: tarihsiz tensip hiçbir talebe bağlanmaz.
                let aday = talepler.iter_mut().find(|t| {
                    t.tensip_no.is_none() && !kalemler.is_empty() && ayni_kume(&t.kalemler, &kalemler) && e.tarih.is_some() && t.talep_tarihi.map(|g| g.date()) <= e.tarih.map(|g| g.date())
                });
                match aday {
                    Some(t) => {
                        t.tensip_no = Some(e.no);
                        t.karar = Some(karar);
                        t.karar_tarihi = e.tarih;
                    }
                    None => eslesmeyen.push(e.no),
                }
            }
            _ => {}
        }
    }
    talepler.sort_by_key(|t| t.talep_no);
    (talepler, eslesmeyen)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn an(s: &str) -> Option<NaiveDateTime> {
        NaiveDateTime::parse_from_str(s, "%d.%m.%Y %H:%M").ok()
    }

    fn e(no: i32, tarih: &str, tur: &str, aciklama: &str, ekler: &[&str]) -> Evrak {
        Evrak { no, tarih: an(tarih), tur: tur.into(), aciklama: aciklama.into(), ekler: ekler.iter().map(|x| x.to_string()).collect() }
    }

    #[test]
    fn kalem_adlari() {
        // Gerçek listelerde görülen adlar.
        assert_eq!(kalemler("Araç Haczi Talebi, Banka Haczi Talebi, "), vec!["arac", "banka"]);
        assert_eq!(kalemler("Gayrimenkul Haczi Talebi, Maaş Haczi Talebi, Alacaklı Olduğu Dosya, SGK Mosip Haczi Talebi, Posta Çeki Haczi Talebi"),
                   vec!["tasinmaz", "maas", "alacak", "sgk", "posta_ceki"]);
        assert_eq!(kalemler("SGK Mossip Haczi Talebi, Taşınır Haciz Talebi, 89-2 İhbarname, Bilinmeyen Kalem, Araç Haczi Talebi, Araç Haczi Talebi"),
                   vec!["sgk", "tasinir", "ihbarname_89_2", "diger", "arac"]);
        assert!(kalemler(" , ").is_empty());
        // Başka taleplerin adları kalem sanılmaz.
        for ad in ["Takibin Kesinleşmesi", "İcra/Ödeme Emrinin Tebliğe Çıkartılması", "Tebligatın PTT aracılığıyla yapılması", "Paranın banka hesabına aktarılması"] {
            assert_eq!(kalem_kodu(ad), None, "{ad}");
        }
        assert_eq!(KALEMLER.len(), 9);
    }

    #[test]
    fn kararlar_ve_ekler() {
        assert_eq!((karar_kodu("Karar/Kabul"), karar_kodu("Karar/ Kabul"), karar_kodu("Karar/Red"), karar_kodu("Karar/ Red")), ("kabul", "kabul", "ret", "ret"));
        assert_eq!((karar_kodu("Karar/ Kısmen Kabul"), karar_kodu("Karar/ Resen"), karar_kodu(""), karar_kodu("Karar")), ("kismen", "resen", "belirsiz", "belirsiz"));
        let ek = |tur: &str, ayrinti: &str, kalemler: &[&'static str]| Some((tur.to_string(), ayrinti.to_string(), kalemler.to_vec()));
        assert_eq!(tensip_eki("Kararla İlişkili Tensip - Genel Haciz Talebi-Araç Haczi Talebi, Banka Haczi Talebi, "),
                   ek("Genel Haciz Talebi", "Araç Haczi Talebi, Banka Haczi Talebi", &["arac", "banka"]));
        assert_eq!(tensip_eki("Kararla İlişkili Tensip - Haciz Kaldırma Talebi"), ek("Haciz Kaldırma Talebi", "", &[]));
        // "Genel Haciz Talebi" bütün portal taleplerinin ortak adıdır: kesinleştirme talebinin tensibinde kalem yoktur.
        assert_eq!(tensip_eki("Kararla İlişkili Tensip - Genel Haciz Talebi-Takibin Kesinleşmesi"), ek("Genel Haciz Talebi", "Takibin Kesinleşmesi", &[]));
        assert_eq!(tensip_eki("Kararla İlişkili Tensip"), ek("", "", &[]));
        assert_eq!(tensip_eki("İtiraz Talebi Evrakı"), None);
    }

    #[test]
    fn siniflar() {
        let s = |tur: &str, ac: &str, ek: &[&str]| siniflandir(tur, ac, &ek.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        assert_eq!(s("Avukat Portal Haciz Talebi", "Araç Haczi Talebi, ", &[]), Some(Sinif::Talep { kalemler: vec!["arac"] }));
        assert_eq!(s("Tensip Zaptı", "Karar/ Red", &["Kararla İlişkili Tensip - Genel Haciz Talebi-Banka Haczi Talebi, "]),
                   Some(Sinif::Tensip { karar: "ret", talep_turu: "Genel Haciz Talebi".into(), ayrinti: "Banka Haczi Talebi".into(), kalemler: vec!["banka"], haciz: true }));
        // Kesinleştirme / tebligat talebinin tensibi haciz tensibi değildir; ayrıntısı korunur.
        assert_eq!(s("Tensip zaptı", "Karar/Kabul", &["Kararla İlişkili Tensip - Genel Haciz Talebi-İcra/Ödeme Emrinin Tebliğe Çıkartılması"]),
                   Some(Sinif::Tensip { karar: "kabul", talep_turu: "Genel Haciz Talebi".into(), ayrinti: "İcra/Ödeme Emrinin Tebliğe Çıkartılması".into(), kalemler: vec![], haciz: false }));
        // Haciz kaldırma talebinin ve eki olmayan tensibin haciz talebiyle ilgisi yoktur.
        assert!(matches!(s("Tensip zaptı", "Karar/Kabul", &["Kararla İlişkili Tensip - Haciz Kaldırma Talebi"]), Some(Sinif::Tensip { haciz: false, karar: "kabul", .. })));
        assert!(matches!(s("Tensip zaptı", "", &[]), Some(Sinif::Tensip { haciz: false, karar: "belirsiz", .. })));
        assert_eq!(s("Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]), Some(Sinif::Islem { kalem: "arac", adim: "ekleme_kaldirma", barkod: None }));
        assert_eq!(s("Taşınmaz Şerh Ekleme Cevap Evrakı", "", &[]), Some(Sinif::Islem { kalem: "tasinmaz", adim: "cevap", barkod: None }));
        assert_eq!(s("Taşınmaz Şerh Kaldırma Yazısı", "", &[]), Some(Sinif::Islem { kalem: "tasinmaz", adim: "kaldirma", barkod: None }));
        assert_eq!(s("İcra Daireleri Haciz Tebliğ Yazısı", "", &[]), Some(Sinif::Islem { kalem: "banka", adim: "islem", barkod: None }));
        assert_eq!(s("89/1 Haciz İhbarnamesi Cevabı", "Kurum Tarafından Gelen Dönüş Yazısı mersule id = 12345678901", &["a.eyp"]),
                   Some(Sinif::Islem { kalem: "banka", adim: "cevap", barkod: Some("12345678901".into()) }));
        assert_eq!(s("Bankadan Gelen Cevap Yazısı", "mersule id=1234", &[]), Some(Sinif::Islem { kalem: "banka", adim: "cevap", barkod: None }), "kısa sayı barkod değildir");
        assert_eq!(s("Haciz Karar Yazısı", "", &[]), Some(Sinif::Islem { kalem: "maas", adim: "islem", barkod: None }));
        assert_eq!(s("Dosya Alacağına Haciz Silme Evrakı", "", &[]), Some(Sinif::Islem { kalem: "alacak", adim: "kaldirma", barkod: None }));
        assert_eq!(s("Maaş Haczi Talebi", "", &[]), Some(Sinif::EskiTalep { kalem: Some("maas") }));
        assert_eq!(s("Genel Haciz Talebi", "", &[]), Some(Sinif::EskiTalep { kalem: None }));
        assert_eq!(s("Tebliğ Mazbatası", "", &[]), None);
        assert_eq!(s("Haciz Kaldırma Talebi", "", &[]), None);
        // Sorgu sonucu belgesi ve tür adından tanınamayan genel yazı (posta çeki haciz yazısı böyle gelir) zincire girmez.
        assert_eq!(s(" PTT Posta Çek", "POSTA ÇEK", &[]), None);
        assert_eq!(s("İcra Dairesi Genel Yazı", "", &[]), None);
        // Posta çeki talebinin tensibi haciz tensibidir (kalemi tanınır).
        assert_eq!(s("Tensip zaptı", "Karar/Kabul", &["Kararla İlişkili Tensip - Genel Haciz Talebi-Posta Çeki Haczi Talebi, "]),
                   Some(Sinif::Tensip { karar: "kabul", talep_turu: "Genel Haciz Talebi".into(), ayrinti: "Posta Çeki Haczi Talebi".into(), kalemler: vec!["posta_ceki"], haciz: true }));
    }

    /// Gerçek tuzak: 30.05 banka talebi, 31.05 araç talebi; 02.06'daki ret banka talebinindi. Sıraya göre eşleşseydi araç
    /// talebi "reddedildi" görünürdü.
    #[test]
    fn tensip_kalemle_eslenir() {
        const EK: &str = "Kararla İlişkili Tensip - Genel Haciz Talebi-";
        let liste = vec![
            e(10, "30.05.2025 10:00", "Avukat Portal Haciz Talebi", "Banka Haczi Talebi, ", &[]),
            e(11, "31.05.2025 09:00", "Avukat Portal Haciz Talebi", "Araç Haczi Talebi, ", &[]),
            e(12, "02.06.2025 14:00", "Tensip zaptı", "Karar/Red", &[&format!("{EK}Banka Haczi Talebi, ")]),
            // Aynı kalemle iki talep (ret üzerine yeniden): kararlar sırayla en eski kararsız talebe bağlanır.
            e(13, "03.06.2025 09:00", "Avukat Portal Haciz Talebi", "Banka Haczi Talebi, ", &[]),
            e(14, "03.06.2025 16:00", "Tensip zaptı", "Karar/ Kabul", &[&format!("{EK}Banka Haczi Talebi, ")]),
            // Çok kalemli talep: küme aynı olmalı (sıra fark etmez).
            e(15, "04.06.2025 09:00", "Avukat Portal Haciz Talebi", "Gayrimenkul Haczi Talebi, Maaş Haczi Talebi, ", &[]),
            e(16, "04.06.2025 15:00", "Tensip zaptı", "Karar/ Kısmen Kabul", &[&format!("{EK}Maaş Haczi Talebi, Gayrimenkul Haczi Talebi, ")]),
            // Haciz kaldırma talebinin tensibi ve ekinde kalem yazmayan haciz tensibi.
            e(17, "05.06.2025 10:00", "Tensip zaptı", "Karar/Kabul", &["Kararla İlişkili Tensip - Haciz Kaldırma Talebi"]),
            e(18, "05.06.2025 11:00", "Tensip zaptı", "Karar/Kabul", &["Kararla İlişkili Tensip - Genel Haciz Talebi"]),
            // Kesinleştirme talebinin tensibi (ek adı yine "Genel Haciz Talebi" ile başlar): haciz zincirine girmez.
            e(20, "05.06.2025 12:00", "Tensip zaptı", "Karar/Kabul", &["Kararla İlişkili Tensip - Genel Haciz Talebi-Takibin Kesinleşmesi"]),
            e(19, "06.06.2025 10:00", "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı", "", &[]),
        ];
        let (t, eslesmeyen) = talepleri_esle(&liste);
        let ozet: Vec<(i32, Option<i32>, Option<&str>)> = t.iter().map(|x| (x.talep_no, x.tensip_no, x.karar)).collect();
        assert_eq!(ozet, vec![(10, Some(12), Some("ret")), (11, None, None), (13, Some(14), Some("kabul")), (15, Some(16), Some("kismen"))]);
        assert_eq!(t[3].kalemler, vec!["tasinmaz", "maas"]);
        assert_eq!(eslesmeyen, vec![18], "ekinde kalem yazmayan haciz tensibi belgesi okununca bağlanır");
        // Talepten ÖNCEKİ günün tensibi o talebe bağlanmaz.
        let (t, eslesmeyen) = talepleri_esle(&[
            e(2, "10.06.2025 09:00", "Avukat Portal Haciz Talebi", "Araç Haczi Talebi, ", &[]),
            e(1, "09.06.2025 17:00", "Tensip zaptı", "Karar/Kabul", &[&format!("{EK}Araç Haczi Talebi, ")]),
        ]);
        assert_eq!((t[0].tensip_no, eslesmeyen), (None, vec![1]));
    }

    /// Gerçek evrak listeleriyle elle sınama (listeler depoya girmez): klasördeki her `*_liste.json`, bir dosyanın
    /// `list_dosya_evraklar` yanıtıdır (ya da sayfa yanıtlarının dizisi). Yalnız sayılar yazdırılır.
    /// `CU_ORNEK_LISTE=<klasör> cargo test --lib icra_haciz_evrak::tests::gercek_listeler -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_listeler() {
        use serde_json::Value;
        use std::collections::BTreeMap;
        let klasor = std::env::var("CU_ORNEK_LISTE").expect("CU_ORNEK_LISTE verilmeli");
        let mut yollar: Vec<_> = std::fs::read_dir(&klasor).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|u| u == "json")).collect();
        yollar.sort();
        let (mut talep_n, mut kararli, mut eslesmeyen_n) = (0usize, 0usize, 0usize);
        let mut kararlar: BTreeMap<&str, usize> = BTreeMap::new();
        let mut siniflar: BTreeMap<String, usize> = BTreeMap::new();
        for p in yollar {
            let v: Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
            let sayfalar: Vec<Value> = match v {
                Value::Array(a) => a,
                o => vec![o],
            };
            let evraklar: Vec<Evrak> = sayfalar
                .iter()
                .flat_map(crate::icra_tebligat::evraklari_duzle)
                .filter_map(|x| {
                    Some(Evrak {
                        no: i32::try_from(x.get("birimEvrakNo")?.as_i64()?).ok()?,
                        tarih: x.get("onaylandigiTarih").and_then(crate::icra_veri::tarih::coz),
                        tur: x.get("tur").and_then(Value::as_str).unwrap_or("").to_string(),
                        aciklama: x.get("aciklama").and_then(Value::as_str).unwrap_or("").to_string(),
                        ekler: x.get("ekEvrakListesi").and_then(Value::as_array).map(|a| a.iter().filter_map(|k| k.get("ekTuru").and_then(Value::as_str)).map(str::to_string).collect()).unwrap_or_default(),
                    })
                })
                .collect();
            for e in &evraklar {
                let ad = match siniflandir(&e.tur, &e.aciklama, &e.ekler) {
                    Some(Sinif::Talep { .. }) => "talep".to_string(),
                    Some(Sinif::EskiTalep { .. }) => "eski talep".to_string(),
                    Some(Sinif::Tensip { haciz, .. }) => format!("tensip ({})", if haciz { "haciz" } else { "başka" }),
                    Some(Sinif::Islem { kalem, adim, barkod }) => format!("{kalem} {adim}{}", if barkod.is_some() { " +barkod" } else { "" }),
                    None => continue,
                };
                *siniflar.entry(ad).or_default() += 1;
            }
            let (t, eslesmeyen) = talepleri_esle(&evraklar);
            talep_n += t.len();
            kararli += t.iter().filter(|x| x.tensip_no.is_some()).count();
            eslesmeyen_n += eslesmeyen.len();
            for x in &t {
                *kararlar.entry(x.karar.unwrap_or("karar yok")).or_default() += 1;
            }
            println!("{:<22} evrak {:>4} | talep {:>2} | kararı bulunan {:>2} | eşlenemeyen haciz tensibi {:>2}",
                     p.file_name().unwrap().to_string_lossy(), evraklar.len(), t.len(), t.iter().filter(|x| x.tensip_no.is_some()).count(), eslesmeyen.len());
        }
        println!("TOPLAM talep {talep_n} | kararı bulunan {kararli} | eşlenemeyen haciz tensibi {eslesmeyen_n} | kararlar {kararlar:?}");
        println!("SINIFLAR {siniflar:?}");
    }
}
