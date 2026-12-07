//! Taleplerim (05.12.2026, kullanıcı isteği): gönderilmiş ama tensip zaptına henüz bağlanmamış talepler. İcra Takip
//! Süreçleri'nde ayrı sekme; Haciz sekmesinin liste altyapısıyla (süzgeç, sıralama, seçim) gösterilir
//! ([`crate::icra_haciz_liste::Gorunum::Talep`]). Yalnız büro veritabanı; UYAP'a istek atmaz.
//!
//! Üç kaynak:
//!   1. Portal haciz talebi zinciri, kararı yok (`karar_bekleniyor`) ya da tensibi okunamamış (`belirsiz`).
//!   2. Avukat portal genel / tebligat talepleri (evrak listesinde "Avukat Portal … Talebi", haciz dışı): kendisinden
//!      sonra (aynı gün dahil) haciz zincirine bağlanmamış bir tensip zaptı yoksa. Tensip, sırayla en eski talebe bağlanır.
//!   3. Programdan gönderilen talepler (`haciz_talebi_gonderim`; gönderildi ya da ulaştığı belirsiz) ki gönderim
//!      gününden sonra dosyanın evrak listesinde hiç portal talebi görülmedi: evrak listesi alınmamış olabilir.
//!      Kullanıcının UYAP portalında (programın vekil sunucusu üzerinden) gönderdiği talepler de buraya yazılır
//!      (kalem `portal`, 07.12.2026; bkz. [`crate::portal_talep`]).
//!
//! Karar süresi 3 iş günü (haciz zinciriyle aynı eşik; zincir satırında zincirin kendi son günü kullanılır, ötekilerde
//! hafta sonu atlanarak sayılır). Talebi [`ESKI_BEKLEYIS_GUN`] günden eski satırlar "Eski kayıt" grubundadır (açılışta gizli).
//!
//! Para çekme talebi (07.12.2026, kullanıcı: "reddiyat banka ödeme dekontu ile ödeme yapılıyor … talebimizin sonucuna
//! ulaştığımız anlamına geliyor"): "Borçlu Tarafından Yapılan Ödemelerin Hesaba Aktarılması" ve "Dosyadaki Avansın
//! İadesi" talepleri, kendisinden sonra (aynı gün dahil) gelen bir "Reddiyat Banka Ödeme Dekontu" ile de sonuçlanmış
//! sayılır (tensip aranmaz). Dekont, sırayla en eski para çekme talebine bağlanır.
//!
//! Elle "Tamamlandı" (07.12.2026, kullanıcı isteği): kabule ilişkin tensip bulunmayan ama işi yapılmış talep işaretlenir
//! (`talep_tamam`, şema 0045); satır "Elle tamamlandı" grubuna geçer (açılışta gizli), oradan geri alınabilir.

use std::collections::HashMap;

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_haciz_liste::{genis, kod, sayi, tarih, tur_adi, tur_grubu, DosyaBilgi, Ham, Hucre, Satir, Sutun, ESKI_BEKLEYIS_GUN};
use crate::icra_sorgu_liste::kume_bul;

fn hata(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Karar (tensip) için beklenen süre: iş günü.
pub const KARAR_IS_GUNU: i64 = 3;

pub const GRUPLAR: [(&str, &str, &str); 6] = [
    ("gecikti", "Karar gecikti", "kritik"),
    ("bekliyor", "Karar bekleniyor", "bilgi"),
    ("gorulmedi", "UYAP'ta görülmedi", "uyari"),
    ("belirsiz", "Tensip okunamadı", "notr"),
    ("eski", "Eski kayıt", "notr"),
    ("tamam", "Elle tamamlandı", "iyi"),
];

/// Anahtar biçimi geçerli mi (`z:` / `e:` / `g:`; bkz. şema 0045).
fn anahtar_gecerli(a: &str) -> bool {
    a.len() <= 120 && matches!(a.split(':').next(), Some("z" | "e" | "g")) && a.chars().all(|c| c.is_alphanumeric() || matches!(c, ':' | '_' | '-'))
}

/// Elle "Tamamlandı" işaretini yazar ya da (`geri`) kaldırır. Yalnız büro veritabanı.
pub fn tamam_yaz<C: GenericClient>(c: &mut C, anahtar: &str, dosya: i64, geri: bool) -> Result<Value, String> {
    let anahtar = anahtar.trim();
    if !anahtar_gecerli(anahtar) {
        return Err("Talep kimliği geçersiz.".into());
    }
    let n = if geri {
        c.execute("DELETE FROM talep_tamam WHERE anahtar = $1", &[&anahtar]).map_err(hata)?
    } else {
        c.execute("INSERT INTO talep_tamam (anahtar, dosya_id) VALUES ($1, $2) ON CONFLICT (anahtar) DO NOTHING", &[&anahtar, &dosya]).map_err(hata)?
    };
    Ok(json!({"degisen": n}))
}

pub static SUTUNLAR: [Sutun; 7] = [
    kod("tur", "Talep"),
    genis("konu", "Konu"),
    tarih("talep_gunu", "Talep günü"),
    sayi("gecen", "Geçen gün"),
    tarih("son", "Karar son günü"),
    kod("kaynak", "Kaynak"),
    tarih("kontrol", "Evrak listesi"),
];

pub const DUZEN: [&str; 12] = ["birim", "dosya_no", "borclu", "grup", "tur", "talep_gunu", "gecen", "son", "konu", "kaynak", "kontrol", "alacakli"];

/// Kaynak sütununun etiketi.
pub fn kaynak_etiketi(kod: &str) -> &'static str {
    match kod {
        "uyap" => "UYAP evrak listesi",
        "program" => "Programdan (UYAP'ta görülmedi)",
        "portal" => "Portaldan gönderildi (evrak listesi alınmadı)",
        _ => "(boş)",
    }
}

/// Para çekme talebi mi (sonucu reddiyat banka ödeme dekontuyla da gelir): hesaba aktarma ya da avans iadesi.
fn para_cekme_mi(aciklama: &str) -> bool {
    let a = aciklama.to_lowercase();
    a.contains("hesaba aktar") || a.contains("avans")
}

/// `g` gününden sonra `n` iş günü (cumartesi / pazar atlanır; resmî tatil sayılmaz).
fn is_gunu_ekle(g: NaiveDate, n: i64) -> NaiveDate {
    let mut x = g;
    let mut kalan = n;
    while kalan > 0 {
        x += Duration::days(1);
        if !matches!(x.weekday(), Weekday::Sat | Weekday::Sun) {
            kalan -= 1;
        }
    }
    x
}

fn grup_bul(talep: Option<NaiveDate>, son: Option<NaiveDate>, ozel: Option<&'static str>, bugun: NaiveDate) -> &'static str {
    if talep.is_some_and(|t| (bugun - t).num_days() > ESKI_BEKLEYIS_GUN) {
        return "eski";
    }
    if let Some(o) = ozel {
        return o;
    }
    match son {
        Some(s) if s < bugun => "gecikti",
        _ => "bekliyor",
    }
}

#[allow(clippy::too_many_arguments)]
fn satir_yap(
    dosya: i64,
    d: &DosyaBilgi,
    zincir: i64,
    kalem: &str,
    tur_metni: String,
    konu: Hucre,
    talep: Option<NaiveDate>,
    son: Option<NaiveDate>,
    kaynak: (&str, Hucre),
    grup: &'static str,
    bugun: NaiveDate,
    anahtar: String,
) -> Satir {
    let gecen = match talep {
        Some(t) => {
            let n = (bugun - t).num_days().max(0);
            Hucre { metin: format!("{n} gün"), sayi: Some(n), ton: if grup == "gecikti" { "kritik" } else { "" }, ..Hucre::default() }
        }
        None => Hucre::default(),
    };
    let son_h = Hucre::tarih(son).ton(if grup == "gecikti" { "kritik" } else { "" }).ek(format!("Tensip zaptı için beklenen süre {KARAR_IS_GUNU} iş günü."));
    let kontrol = Hucre::tarih(d.kontrol).ek("Dosyanın evrak listesinin UYAP'tan son alındığı gün. Tensip zaptı ancak evrak listesi alınınca görünür.");
    let mut k = kaynak.1;
    k.deger = vec![kaynak.0.to_string()];
    Satir {
        zincir,
        dosya,
        birim: d.birim.clone(),
        dosya_no: d.dosya_no.clone(),
        yil: d.yil,
        sira_no: d.sira_no,
        acilis: d.acilis,
        alacaklilar: d.alacaklilar.clone(),
        borclular: d.borclular.clone(),
        kume: kume_bul(&d.birim),
        istek: d.istek,
        tur: kalem.to_string(),
        tg: tur_grubu(kalem),
        grup,
        alan: vec![Hucre::kodlu(tur_metni, kalem), konu, Hucre::tarih(talep), gecen, son_h, k, kontrol],
        ilk_gun: talep,
        anahtar,
    }
}

/// Taleplerim satırları. `hamlar`: kapsamdaki haciz zincirleri; `dosyalar`: listede gösterilebilen dosyalar.
pub fn satirlar<C: GenericClient>(c: &mut C, hamlar: &[Ham], dosyalar: &HashMap<i64, DosyaBilgi>, bugun: NaiveDate) -> Result<Vec<Satir>, String> {
    let mut out = Vec::new();
    let idler: Vec<i64> = dosyalar.keys().copied().collect();
    let tamamlar: std::collections::HashSet<String> = if idler.is_empty() {
        Default::default()
    } else {
        c.query("SELECT anahtar FROM talep_tamam WHERE dosya_id = ANY($1)", &[&idler]).map_err(hata)?.iter().map(|r| r.get(0)).collect()
    };
    // Elle tamamlanan talep "tamam" grubuna geçer (eski olsa da: geri alınabilsin diye ayrı görünür).
    let tamam_mi = |a: &str, g: &'static str| if tamamlar.contains(a) { "tamam" } else { g };
    // 1) Portal haciz talebi zincirleri.
    for h in hamlar.iter().filter(|h| h.kaynak == "portal" && (h.karar.is_none() || h.karar.as_deref() == Some("belirsiz"))) {
        let Some(d) = dosyalar.get(&h.dosya) else { continue };
        let konular: Vec<String> = h.ayrinti["konular"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
        let konu = if konular.is_empty() { Hucre::default().ek("Talebin konusu okunmadı.") } else { Hucre::metin(konular.join(" · ")).ek(konular.join("\n")) };
        let son = if h.bekleme.as_deref() == Some("karar") { h.bek_son } else { h.talep.map(|t| is_gunu_ekle(t, KARAR_IS_GUNU)) };
        let belirsiz = h.karar.is_some();
        let anahtar = format!("z:{}:{}:{}", h.dosya, h.talep_no.unwrap_or(0), h.kalem);
        let grup = tamam_mi(&anahtar, grup_bul(h.talep, son, belirsiz.then_some("belirsiz"), bugun));
        let kaynak = Hucre::metin(kaynak_etiketi("uyap")).ek(if belirsiz {
            "Talepten sonra bir tensip zaptı var ama eki okunamadığı için bu talebe ait olup olmadığı bilinmiyor."
        } else {
            "Portal haciz talebi evrak listesinde; tensip zaptı henüz yok."
        });
        out.push(satir_yap(h.dosya, d, h.id, &h.kalem, format!("{} haczi", tur_adi(&h.kalem)), konu, h.talep, son, ("uyap", kaynak), grup, bugun, anahtar));
    }

    if idler.is_empty() {
        return Ok(out);
    }
    // Dosyaların portal talebi günleri (programdan gönderilenin UYAP'ta görülüp görülmediği için).
    let mut talep_gunleri: HashMap<i64, Vec<NaiveDate>> = HashMap::new();
    for r in c
        .query("SELECT dosya_id, evrak_tarihi::date FROM evrak WHERE dosya_id = ANY($1) AND evrak_turu ILIKE 'Avukat Portal%' AND evrak_tarihi IS NOT NULL", &[&idler])
        .map_err(hata)?
    {
        talep_gunleri.entry(r.get(0)).or_default().push(r.get(1));
    }

    // 2) Genel / tebligat portal talepleri ve haciz zincirine bağlanmamış tensipler.
    let mut tensipler: HashMap<i64, Vec<(NaiveDate, bool)>> = HashMap::new();
    for r in c
        .query(
            "SELECT e.dosya_id, e.evrak_tarihi::date FROM evrak e
              WHERE e.dosya_id = ANY($1) AND e.evrak_turu ILIKE 'Tensip%' AND e.evrak_tarihi IS NOT NULL
                AND NOT EXISTS (SELECT 1 FROM haciz_zincir z WHERE z.dosya_id = e.dosya_id AND z.tensip_evrak_no = e.birim_evrak_no)
              ORDER BY e.evrak_tarihi, e.birim_evrak_no",
            &[&idler],
        )
        .map_err(hata)?
    {
        tensipler.entry(r.get(0)).or_default().push((r.get(1), false));
    }
    // Reddiyat banka ödeme dekontları (para çekme taleplerinin sonucu).
    let mut dekontlar: HashMap<i64, Vec<(NaiveDate, bool)>> = HashMap::new();
    for r in c
        .query(
            "SELECT dosya_id, evrak_tarihi::date FROM evrak
              WHERE dosya_id = ANY($1) AND evrak_turu ILIKE 'Reddiyat Banka%Dekont%' AND evrak_tarihi IS NOT NULL
              ORDER BY evrak_tarihi, birim_evrak_no",
            &[&idler],
        )
        .map_err(hata)?
    {
        dekontlar.entry(r.get(0)).or_default().push((r.get(1), false));
    }
    for r in c
        .query(
            "SELECT dosya_id, evrak_turu, aciklama, evrak_tarihi::date, birim_evrak_no FROM evrak
              WHERE dosya_id = ANY($1) AND evrak_turu ILIKE 'Avukat Portal%' AND evrak_turu NOT ILIKE '%haciz%' AND evrak_tarihi IS NOT NULL
              ORDER BY evrak_tarihi, birim_evrak_no",
            &[&idler],
        )
        .map_err(hata)?
    {
        let (dosya, tur, aciklama, gun): (i64, String, String, NaiveDate) = (r.get(0), r.get(1), r.get(2), r.get(3));
        let anahtar = format!("e:{dosya}:{}", r.get::<_, i32>(4));
        let Some(d) = dosyalar.get(&dosya) else { continue };
        if para_cekme_mi(&aciklama) {
            if let Some(t) = dekontlar.get_mut(&dosya).and_then(|l| l.iter_mut().find(|(g, kullanildi)| !kullanildi && *g >= gun)) {
                t.1 = true;
                continue;
            }
        }
        if let Some(t) = tensipler.get_mut(&dosya).and_then(|l| l.iter_mut().find(|(g, kullanildi)| !kullanildi && *g >= gun)) {
            t.1 = true;
            continue;
        }
        let ad = tur.trim().trim_start_matches("Avukat Portal").trim().to_string();
        let ad = if ad.is_empty() { "Genel talep".to_string() } else { ad };
        let son = Some(is_gunu_ekle(gun, KARAR_IS_GUNU));
        let grup = tamam_mi(&anahtar, grup_bul(Some(gun), son, None, bugun));
        let konu = if aciklama.trim().is_empty() { Hucre::default() } else { Hucre::metin(aciklama.trim()).ek(aciklama.trim()) };
        let kaynak = Hucre::metin(kaynak_etiketi("uyap")).ek("Portal talebi evrak listesinde; sonrasında bağlanabilecek bir tensip zaptı yok.");
        out.push(satir_yap(dosya, d, 0, "genel", ad, konu, Some(gun), son, ("uyap", kaynak), grup, bugun, anahtar));
    }

    // 3) Programdan gönderilen, UYAP evrak listesinde henüz görülmeyen talepler.
    for r in c
        .query(
            "SELECT dosya_id, kalem, konu, (zaman AT TIME ZONE 'Europe/Istanbul')::date, sonuc, mesaj, id, konu_anahtari FROM haciz_talebi_gonderim
              WHERE dosya_id = ANY($1) AND sonuc IN ('gonderildi', 'belirsiz') ORDER BY zaman",
            &[&idler],
        )
        .map_err(hata)?
    {
        let (dosya, kalem, konu, gun, sonuc, mesaj): (i64, String, String, NaiveDate, String, String) = (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4), r.get(5));
        let Some(d) = dosyalar.get(&dosya) else { continue };
        let anahtar = format!("g:{}", r.get::<_, i64>(6));
        let grup_kodu: String = r.get(7);
        if talep_gunleri.get(&dosya).is_some_and(|l| l.iter().any(|g| *g >= gun)) {
            continue;
        }
        // Portaldan gönderilen (vekil sunucuda yakalanan, `portal_talep`): talep grubu konu_anahtari'nda.
        let portal = kalem == "portal";
        let tur_metni = if portal {
            crate::portal_talep::grup_turu(&grup_kodu).to_string()
        } else if kalem == "talep" {
            "Genel talep".to_string()
        } else {
            format!("{} haczi", tur_adi(&kalem))
        };
        let kalem = if kalem == "talep" || portal { "genel".to_string() } else { kalem };
        let mut konu_h = if konu.trim().is_empty() { Hucre::default() } else { Hucre::metin(konu.trim()).ek(konu.trim()) };
        if sonuc == "belirsiz" {
            konu_h = konu_h.ek(format!("Gönderimin UYAP'a ulaştığı kesin değil{}.", if mesaj.trim().is_empty() { String::new() } else { format!(" ({})", mesaj.trim()) }));
        }
        let ek = if d.kontrol.is_some_and(|k| k >= gun) {
            "Evrak listesi gönderimden sonra alındı ama talep görünmüyor: UYAP'ta kontrol edin."
        } else {
            "Evrak listesi gönderimden sonra alınmadı: “Haciz durumu…” ya da dosya penceresinde “Dosyayı UYAP'tan al”."
        };
        let son = Some(is_gunu_ekle(gun, KARAR_IS_GUNU));
        let grup = tamam_mi(&anahtar, grup_bul(Some(gun), son, Some("gorulmedi"), bugun));
        let kaynak = if portal { "portal" } else { "program" };
        out.push(satir_yap(dosya, d, 0, &kalem, tur_metni, konu_h, Some(gun), son, (kaynak, Hucre::metin(kaynak_etiketi(kaynak)).ek(ek)), grup, bugun, anahtar));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_gunu_ve_grup() {
        let g = |y, m, d| NaiveDate::from_ymd_opt(y, m, d).unwrap();
        // Cuma + 3 iş günü = çarşamba.
        assert_eq!(is_gunu_ekle(g(2026, 12, 4), 3), g(2026, 12, 9));
        let bugun = g(2026, 12, 10);
        assert_eq!(grup_bul(Some(g(2026, 12, 4)), Some(g(2026, 12, 9)), None, bugun), "gecikti");
        assert_eq!(grup_bul(Some(g(2026, 12, 9)), Some(g(2026, 12, 14)), None, bugun), "bekliyor");
        assert_eq!(grup_bul(Some(g(2026, 12, 9)), None, Some("gorulmedi"), bugun), "gorulmedi");
        assert_eq!(grup_bul(Some(g(2026, 9, 1)), None, Some("gorulmedi"), bugun), "eski");
    }

    #[test]
    fn para_cekme() {
        assert!(para_cekme_mi("Borçlu Tarafından Yapılan Ödemelerin Hesaba Aktarılması, "));
        assert!(para_cekme_mi("Dosyadaki Avansın İadesi, "));
        assert!(!para_cekme_mi("Takibin Kesinleşmesi, "));
        assert!(!para_cekme_mi("İİK.121. Maddeye Göre Yetki Verilmesi, "));
    }

    #[test]
    fn anahtar_bicimi() {
        assert!(anahtar_gecerli("z:12:345:maas"));
        assert!(anahtar_gecerli("e:12:9876"));
        assert!(anahtar_gecerli("g:77"));
        assert!(!anahtar_gecerli("x:1"));
        assert!(!anahtar_gecerli("z:1'; DROP"));
        assert!(!anahtar_gecerli(""));
    }
}
