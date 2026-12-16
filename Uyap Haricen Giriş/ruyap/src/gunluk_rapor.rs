//! Günlük iş raporu (09.12.2026, kullanıcı isteği: "günlük yaptığım çalışmaları, gönderdiğim talepleri; sonuçlarını
//! (ret ya da kabul olarak, talep içeriği ve sonuç metni içeriği ile) iş listesinde ertelediğim, olumlu ya da olumsuz
//! tamamladığım (gerekçesi ile birlikte) … Günlük iş raporu olarak pdf … patronum cokluuyap.com üzerinden menü olarak
//! da görebilsin"). Plan: `docs/claude-notlar/planlar/gunluk-is-raporu.md`.
//!
//! Bir gün ya da aralık için kişi başına:
//!   • Talepler: aralıkta gönderilen ya da sonuçlanan talepler (Taleplerim satırları, [`crate::icra_taleplerim`]).
//!     Sonuç, talebi gönderenin raporuna girer; elle "Tamamlandı" işaretlenen talep işaretleyenin raporuna. Talebin
//!     içeriği: programdan gönderilende gönderim kaydındaki evrak metni (şema 0048), yoksa kayıtlı talep belgesi
//!     (`evrak_belge`, `talepAciklama`), yoksa evrak listesindeki konu. Sonuç metni: kayıtlı tensip zaptı
//!     (`kararAciklama`). Belgesi kayıtlı olmayanlar [`Rapor::eksik`]te: kullanıcı onaylarsa UYAP'tan indirilir
//!     (ayrı iş; bu modül UYAP'a istek ATMAZ).
//!   • İşler: İş Listesi'nde tamamlanan (olumlu / olumsuz, sonuç notu = gerekçe), onaya gönderilen ve iptal edilen
//!     işler (`gorev_olay`, tür `durum`); ertelemeler (`gorev_erteleme`: eski → yeni tarih, gerekçe, karar).
//!     Özel (gizli) iş yalnız sahibinin kendi raporunda görünür; arşive girmez.
//!   • 12.12.2026 eklenenler (kullanıcı: "o gün açılan takipler (o kullanıcının oturumu ile açılmış olanlar), yapılan
//!     telefon görüşmeleri, onaya sunulan hususlar ve yapılan işler eklensin … pdf çıkarken de nelerin görünüp
//!     görünmeyeceği raporu oluşturan kullanıcı tarafından seçilebilsin"; "dosya tarafları da raporda görüntülensin"):
//!     – Açılan takipler (`takip_acilis`, şema 0050; harç ödendiği anda `yeni_takip` yazar, ödemeyi yapan oturumun hesabı).
//!     – Görüşmeler (`iletisim_notu`, bütün şekiller): görüşmeyi yapan büro kullanıcısının, yoksa notu yazanın raporunda.
//!     – Onaya sunulanlar: onaya gönderilen işler ve belgeler (karar: işin bir sonraki durum olayı) ve onay isteyen
//!       ertelemeler. Onay istemeyen erteleme "Ertelenen işler"de kalır.
//!     – Programdaki UYAP işleri (`guncelleme_kaydi.hesap`; kendiliğinden çalışan işler girmez) ve elle yazılan iş
//!       kayıtları (`gunluk_is_kaydi`).
//!     – Dosya tarafları (alacaklı, borçlu) her dosya satırında.
//!     PDF'te bölümler seçilir ([`bolum_secimi`]); bağlantılar [`BAGLANTI_KOKU`]'na gider.
//!
//! Kim neyi görür (kullanıcı kararı 09.12.2026): yönetici herkesi ya da seçtiği kişiyi, üye yalnız kendini (uçta
//! [`crate::icra_api`] uygular). Gönderen bilinmeyen talepler (UYAP'a programın dışından gönderilmiş) "Gönderen
//! bilinmiyor" başlığında yalnız herkesin raporunda.
//!
//! Gün sonu arşivi ([`arsivle`]): o günün bütün personel raporu `gunluk_rapor_arsiv`e (şema 0049) yazılır. UYAP'a istek
//! atmaz ("UYAP'tan robotla veri çekilmez").

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Datelike, NaiveDate, NaiveDateTime};
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_haciz_liste::Satir;
use crate::icra_taleplerim::{hucre, sonuc_etiketi};

fn hata(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Raporun en uzun aralığı (gün).
pub const EN_UZUN_ARALIK: i64 = 31;
/// Metinlerin rapordaki en çok uzunluğu (karakter).
const METIN_SINIRI: usize = 3000;
/// Kimin yaptığı bilinmeyen kayıtların başlığı (kişi anahtarı boş): gönderen bilinmeyen talepler, UYAP açılış tarihinden bulunan takipler.
pub const BILINMEYEN: &str = "Kimin yaptığı bilinmiyor";

/// Raporun kapsamı.
#[derive(Debug, Clone, PartialEq)]
pub struct Kapsam {
    pub bas: NaiveDate,
    pub son: NaiveDate,
    /// Tek kişinin raporu (hesap adı); `None`: herkes.
    pub personel: Option<String>,
    /// Raporu açan hesap: özel (gizli) işleri yalnız kendi raporunda görür. `None`: kimse (arşiv).
    pub bakan: Option<String>,
}

impl Kapsam {
    pub fn oku(q: &HashMap<String, String>, bugun: NaiveDate) -> Result<Kapsam, String> {
        let gun = |a: &str| q.get(a).filter(|v| !v.trim().is_empty()).map(|v| crate::icra_veri::tarih::gun_coz(v).ok_or_else(|| format!("Tarih anlaşılamadı: {v}")));
        let bas = gun("bas").transpose()?.unwrap_or(bugun);
        let son = gun("son").transpose()?.unwrap_or(bas);
        if son < bas {
            return Err("Bitiş günü başlangıçtan önce olamaz.".into());
        }
        if (son - bas).num_days() >= EN_UZUN_ARALIK {
            return Err(format!("Rapor en çok {EN_UZUN_ARALIK} günlük olabilir."));
        }
        let personel = q.get("personel").map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
        Ok(Kapsam { bas, son, personel, bakan: None })
    }

    fn icinde(&self, g: Option<NaiveDate>) -> bool {
        g.is_some_and(|g| g >= self.bas && g <= self.son)
    }

    /// Bu kişinin işi rapora girer mi.
    fn kisi(&self, hesap: &str) -> bool {
        match &self.personel {
            Some(p) => p == hesap,
            None => true,
        }
    }
}

fn sade(s: &str) -> String {
    let t: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > METIN_SINIRI {
        let mut k: String = t.chars().take(METIN_SINIRI).collect();
        k.push('…');
        k
    } else {
        t
    }
}

fn gun_metni(g: NaiveDate) -> String {
    g.format("%d.%m.%Y").to_string()
}

fn ce_gunu(h: &crate::icra_haciz_liste::Hucre) -> Option<NaiveDate> {
    h.sayi.and_then(|n| NaiveDate::from_num_days_from_ce_opt(i32::try_from(n).ok()?))
}

/// Kayıtlı belgenin metni: UDF'de verilen alan (ör. `kararAciklama`), yoksa belgenin bütün metni. Kayıtlı değilse `None`.
fn belge_metni<C: GenericClient>(c: &mut C, dosya: i64, no: i32, alan: &str) -> Result<Option<String>, String> {
    let Some(r) = c
        .query_opt(
            "SELECT e.metin, b.veri FROM evrak_belge e LEFT JOIN belge_icerik b ON b.ozet = e.ozet
              WHERE e.dosya_id = $1 AND e.birim_evrak_no = $2 AND e.ek_sira = 0",
            &[&dosya, &no],
        )
        .map_err(hata)?
    else {
        return Ok(None);
    };
    let metin: String = r.get(0);
    let veri: Option<Vec<u8>> = r.get(1);
    let udf = veri.as_deref().and_then(crate::udf_oku::oku_her_bicim);
    let secilen = udf.as_ref().and_then(|u| u.alan(alan).map(str::to_string)).filter(|s| !s.trim().is_empty());
    let t = secilen.or_else(|| udf.map(|u| u.metin)).filter(|s| !s.trim().is_empty()).unwrap_or(metin);
    Ok(Some(sade(&t)))
}

/// Raporun bir talebi.
#[derive(Debug, Clone, Default)]
struct RaporTalebi {
    kisi: String,
    dosya: i64,
    tur: String,
    talep_gunu: Option<NaiveDate>,
    gonderildi: bool,
    sonuclandi: bool,
    kaynak: String,
    konu: String,
    metin: String,
    metin_kaynagi: &'static str,
    sonuc_kod: String,
    sonuc_gunu: Option<NaiveDate>,
    sonuc_metni: String,
    talep_evrak: Option<i32>,
    sonuc_evrak: Option<i32>,
}

impl RaporTalebi {
    fn json(&self) -> Value {
        let sonuc = (!self.sonuc_kod.is_empty()).then(|| {
            json!({"kod": self.sonuc_kod, "etiket": sonuc_etiketi(&self.sonuc_kod), "gun": self.sonuc_gunu.map(gun_metni),
                   "metin": self.sonuc_metni, "evrak": self.sonuc_evrak})
        });
        json!({"dosya": self.dosya, "tur": self.tur, "gun": self.talep_gunu.map(gun_metni), "gonderildi": self.gonderildi,
               "sonuclandi": self.sonuclandi, "kaynak": self.kaynak, "konu": self.konu, "metin": self.metin,
               "metin_kaynagi": self.metin_kaynagi, "evrak": self.talep_evrak, "sonuc": sonuc})
    }
}

/// Bir kişinin raporu.
#[derive(Debug, Default)]
struct KisiRaporu {
    takipler: Vec<Value>,
    talepler: Vec<RaporTalebi>,
    gorusmeler: Vec<Value>,
    onaylar: Vec<Value>,
    /// İş Listesi'nde tamamlanan ve iptal edilen işler.
    isler: Vec<Value>,
    uyap_isleri: Vec<Value>,
    elle: Vec<Value>,
    ertelemeler: Vec<Value>,
    /// Sade rapor (15.12.2026): başkasının istediği işler (işi isteyen ya da açan, sorumludan başkası). Kapanmamış olan
    /// her gün görünür; kapanan, kapandığı gün.
    verilen_isler: Vec<Value>,
}

/// Onaya sunulan işin kararı: işin onaydan sonraki ilk durum olayı. `kendisi`: kararı sunan verdi (geri çekti).
fn onay_sonucu(sonraki: Option<&str>, kendisi: bool) -> (&'static str, &'static str) {
    match sonraki {
        None => ("bekliyor", "Bekliyor"),
        Some("tamamlandi") => ("onaylandi", "Onaylandı"),
        Some("iptal") => ("iptal", "İptal edildi"),
        Some(_) if kendisi => ("geri_cekildi", "Geri çekildi"),
        Some(_) => ("geri", "Geri gönderildi"),
    }
}

/// "GG.AA.YYYY SS:DD" → sıralanabilir anahtar.
fn zaman_sirasi(z: &str) -> String {
    match (z.get(6..10), z.get(3..5), z.get(0..2), z.get(10..)) {
        (Some(y), Some(a), Some(g), Some(s)) => format!("{y}{a}{g}{s}"),
        _ => z.to_string(),
    }
}

/// Daire adının karşılaştırma anahtarı: büyük harf, i / ı / İ / I aynı, yalnız harf ve rakam (UYAP iletisi "Izmir 10.
/// Icra Dairesi" yazabiliyor, veritabanında "İzmir 10. İcra Dairesi").
pub fn daire_anahtari(s: &str) -> String {
    s.chars()
        .flat_map(char::to_uppercase)
        .map(|c| if c == 'İ' { 'I' } else { c })
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// UYAP işinin rapordaki adı (`icra_guncelle::Mod::kod`; ekranla aynı adlar, `icra.js` GT_TUR).
fn uyap_is_adi(tur: &str) -> &'static str {
    match tur {
        "liste" => "Yeni ve kapanan dosyalar",
        "taraf" => "Eksik taraflar",
        "tebligat" => "Tebligatlar",
        "ptt" => "PTT sorgusu",
        "dosya" => "Tek dosya: UYAP'tan alma",
        "takip" => "Eksik takip türleri",
        "takip_listesi" => "Takip türü listesi",
        "hepsi" => "Yeni ve kapanan dosyalar, eksik taraflar ve takip türleri",
        "kesinlesme" => "Kesinleşme durumu",
        "kesinlestirme_talebi" => "Kesinleştirme talepleri",
        "mernis" => "Mernis sorgusu",
        "yeniden_teblig" => "Yeniden tebliğ talepleri",
        "sorgu" => "Sorgu sırası",
        "haciz" => "Haciz durumu",
        "ara" => "UYAP'ta dosya arama",
        _ => "UYAP işi",
    }
}

fn uyap_is_durumu(d: &str) -> &'static str {
    match d {
        "bitti" => "Bitti",
        "iptal" => "Durduruldu",
        "hata" => "Hata",
        _ => "Sürüyor",
    }
}

/// Rapor (JSON). `bugun`: Taleplerim satırlarının hesap günü. UYAP'a istek atmaz.
pub fn rapor<C: GenericClient>(c: &mut C, k: &Kapsam, bugun: NaiveDate) -> Result<Value, String> {
    let adlar: HashMap<String, String> =
        c.query("SELECT hesap_adi, ad FROM kullanici", &[]).map_err(hata)?.iter().map(|r| (r.get::<_, String>(0), r.get::<_, String>(1))).collect();
    let ad = |h: &str| -> String {
        if h.is_empty() {
            return BILINMEYEN.to_string();
        }
        adlar.get(h).map(|a| a.trim()).filter(|a| !a.is_empty()).map(str::to_string).unwrap_or_else(|| h.split('@').next().unwrap_or(h).to_string())
    };
    let mut kisiler: BTreeMap<String, KisiRaporu> = BTreeMap::new();
    let mut dosyalar: HashSet<i64> = HashSet::new();

    // ── Talepler ──
    let satirlar: Vec<Satir> = crate::icra_haciz_liste::satirlari_oku_rapor(c, bugun, Some(k.bas))?.talep;
    // Haciz zincirinin tensibi (zincir kimliği → tensip evrak no).
    let zincirler: Vec<i64> = satirlar.iter().filter(|s| s.zincir > 0).map(|s| s.zincir).collect();
    let tensipler: HashMap<i64, i32> = if zincirler.is_empty() {
        HashMap::new()
    } else {
        c.query("SELECT id, tensip_evrak_no FROM haciz_zincir WHERE id = ANY($1) AND tensip_evrak_no IS NOT NULL", &[&zincirler])
            .map_err(hata)?
            .iter()
            .map(|r| (r.get(0), r.get(1)))
            .collect()
    };
    let mut secilen: Vec<RaporTalebi> = Vec::new();
    for s in &satirlar {
        let Some(bag) = s.bag.as_deref() else { continue };
        let sonuc_kod = hucre(s, "sonuc").deger.first().cloned().unwrap_or_default();
        let sonuc_gunu = ce_gunu(hucre(s, "sonuc_gunu"));
        let gonderildi = k.icinde(s.ilk_gun) && k.kisi(&bag.gonderen_hesap);
        // Kendiliğinden sonuç gönderenin, elle tamamlama işaretleyenin işi.
        let sonuc_sahibi = if s.grup == "tamam" { &bag.tamamlayan_hesap } else { &bag.gonderen_hesap };
        let sonuclandi = matches!(s.grup, "sonuc" | "tamam") && k.icinde(sonuc_gunu) && k.kisi(sonuc_sahibi);
        if !gonderildi && !sonuclandi {
            continue;
        }
        // Tek kişinin raporunda gönderen bilinmeyen talep yoktur (yukarıda elendi); kişi: talebi gönderen, yalnız elle
        // tamamlanıp aralıkta gönderilmemişse işaretleyen.
        let kisi = if !gonderildi && s.grup == "tamam" { bag.tamamlayan_hesap.clone() } else { bag.gonderen_hesap.clone() };
        let sonuc_evrak = bag.sonuc_evrak.or_else(|| (s.zincir > 0 && s.grup == "sonuc").then(|| tensipler.get(&s.zincir).copied()).flatten());
        dosyalar.insert(s.dosya);
        secilen.push(RaporTalebi {
            kisi,
            dosya: s.dosya,
            tur: hucre(s, "tur").metin.clone(),
            talep_gunu: s.ilk_gun,
            gonderildi,
            sonuclandi,
            kaynak: crate::icra_taleplerim::kaynak_etiketi(hucre(s, "kaynak").deger.first().map(String::as_str).unwrap_or("")).to_string(),
            konu: hucre(s, "konu").metin.clone(),
            sonuc_kod: if matches!(s.grup, "sonuc" | "tamam") { sonuc_kod } else { String::new() },
            sonuc_gunu,
            talep_evrak: bag.talep_evrak,
            sonuc_evrak,
            metin_kaynagi: "",
            metin: String::new(),
            sonuc_metni: String::new(),
        });
        // Gönderim kaydının evrak metni (programdan gönderilen talep).
        if let Some(g) = bag.gonderim {
            let m: String = c.query_opt("SELECT evrak_metni FROM haciz_talebi_gonderim WHERE id = $1", &[&g]).map_err(hata)?.map(|r| r.get(0)).unwrap_or_default();
            if !m.trim().is_empty() {
                let t = secilen.last_mut().expect("az önce eklendi");
                t.metin = sade(&m);
                t.metin_kaynagi = "program";
            }
        }
    }
    let mut eksik: Vec<Value> = Vec::new();
    for t in &mut secilen {
        if t.metin.is_empty() {
            if let Some(no) = t.talep_evrak {
                match belge_metni(c, t.dosya, no, "talepAciklama")? {
                    Some(m) if !m.is_empty() => {
                        t.metin = m;
                        t.metin_kaynagi = "belge";
                    }
                    Some(_) => {}
                    None => eksik.push(json!({"dosya": t.dosya, "evrak": no, "ne": "talep"})),
                }
            }
        }
        if t.metin.is_empty() && !t.konu.is_empty() {
            t.metin = t.konu.clone();
            t.metin_kaynagi = "konu";
        }
        if let Some(no) = t.sonuc_evrak.filter(|_| t.sonuc_kod != "elle") {
            match belge_metni(c, t.dosya, no, "kararAciklama")? {
                Some(m) => t.sonuc_metni = m,
                None if t.sonuc_kod != "dekont" => eksik.push(json!({"dosya": t.dosya, "evrak": no, "ne": "tensip"})),
                None => {}
            }
        }
    }
    secilen.sort_by(|a, b| (a.talep_gunu, a.dosya).cmp(&(b.talep_gunu, b.dosya)));
    for t in secilen {
        kisiler.entry(t.kisi.clone()).or_default().talepler.push(t);
    }

    // ── İş Listesi: tamamlanan ve iptal edilen işler (onaya gönderilenler aşağıda "Onaya sunulanlar"da) ──
    let gizli_kosulu = "(NOT g.gizli OR (k.hesap_adi IS NOT NULL AND k.hesap_adi = $3))";
    let bakan = k.bakan.clone().unwrap_or_default();
    for r in c
        .query(
            &format!(
                "SELECT (o.olusturulma AT TIME ZONE 'Europe/Istanbul'), coalesce(k.hesap_adi, ''), o.ayrinti, g.id, g.baslik, g.dosya_id,
                        g.birim_adi, g.dosya_no, g.taraf_adi, g.sonuc, g.sonuc_notu
                   FROM gorev_olay o JOIN gorev g ON g.id = o.gorev_id LEFT JOIN kullanici k ON k.id = o.kullanici_id
                  WHERE o.tur = 'durum' AND o.ayrinti->>'yeni' IN ('tamamlandi', 'iptal')
                    AND (o.olusturulma AT TIME ZONE 'Europe/Istanbul')::date BETWEEN $1 AND $2 AND {gizli_kosulu}
                    -- Soranın kendi iptal ettiği soru işi rapora girmez (geri çekilen soru gibi; 15.12.2026).
                    AND NOT (o.ayrinti->>'yeni' = 'iptal' AND o.kullanici_id IS NOT DISTINCT FROM g.olusturan_id
                             AND EXISTS (SELECT 1 FROM gorev_soru s WHERE s.gorev_id = g.id))
                  ORDER BY o.olusturulma, o.id"
            ),
            &[&k.bas, &k.son, &bakan],
        )
        .map_err(hata)?
    {
        let hesap: String = r.get(1);
        if !k.kisi(&hesap) {
            continue;
        }
        let zaman: NaiveDateTime = r.get(0);
        let a: Value = r.get(2);
        let yeni = a["yeni"].as_str().unwrap_or("").to_string();
        // Sonuç ve notu olayın kendisinden; onaylayanın olayında yoksa işin son hâlinden.
        let mut sonuc = a["sonuc"].as_str().unwrap_or("").to_string();
        let mut notu = a["not"].as_str().unwrap_or("").trim().to_string();
        if sonuc.is_empty() && yeni != "iptal" {
            sonuc = r.get(9);
        }
        if notu.is_empty() && yeni != "iptal" {
            notu = r.get::<_, String>(10).trim().to_string();
        }
        let dosya: Option<i64> = r.get(5);
        dosyalar.extend(dosya);
        // Onay bekleyen işi onaylayan: onun raporunda "Onaylayarak tamamladı".
        let onaylayarak = yeni == "tamamlandi" && a["eski"].as_str() == Some("onayda");
        kisiler.entry(hesap).or_default().isler.push(json!({
            "gorev": r.get::<_, i64>(3), "baslik": r.get::<_, String>(4), "dosya": dosya, "birim": r.get::<_, String>(6),
            "dosya_no": r.get::<_, String>(7), "taraf": r.get::<_, String>(8), "zaman": zaman.format("%d.%m.%Y %H:%M").to_string(),
            "durum": yeni, "durum_etiket": if onaylayarak { "Onaylayarak tamamladı" } else { durum_etiketi(&yeni) },
            "sonuc": sonuc, "sonuc_etiketi": sonuc_etiketi_is(&sonuc), "not": notu,
        }));
    }
    // ── Onaya sunulanlar: işler ve belgeler (kararı işin bir sonraki durum olayından) ──
    // Dönemden önce sunulup dönem başında hâlâ kararı bekleyenler de her gün raporda yer alır ("devreden"; kullanıcı
    // 14.12.2026: "açık olan soruların da her gün raporda yer alması gerekiyordu").
    for r in c
        .query(
            &format!(
                "SELECT (o.olusturulma AT TIME ZONE 'Europe/Istanbul'), coalesce(k.hesap_adi, ''), o.ayrinti, g.id, g.baslik, g.dosya_id,
                        g.birim_adi, g.dosya_no, g.taraf_adi, g.aciklama,
                        coalesce((SELECT string_agg(b.ad, ', ' ORDER BY b.ad) FROM gorev_belge gb JOIN belge b ON b.id = gb.belge_id WHERE gb.gorev_id = g.id), ''),
                        x.ayrinti, (x.olusturulma AT TIME ZONE 'Europe/Istanbul'), coalesce(NULLIF(btrim(kx.ad), ''), kx.hesap_adi, ''), x.kullanici_id = o.kullanici_id,
                        coalesce((SELECT string_agg(coalesce(NULLIF(btrim(ko.ad), ''), ko.hesap_adi), ', ' ORDER BY ko.ad)
                                    FROM gorev_kisi gk JOIN kullanici ko ON ko.id = gk.kullanici_id WHERE gk.gorev_id = g.id AND gk.rol = 'onaylayici'), '')
                   FROM gorev_olay o JOIN gorev g ON g.id = o.gorev_id LEFT JOIN kullanici k ON k.id = o.kullanici_id
                   LEFT JOIN LATERAL (SELECT o2.ayrinti, o2.olusturulma, o2.kullanici_id FROM gorev_olay o2
                                       WHERE o2.gorev_id = o.gorev_id AND o2.tur = 'durum' AND o2.id > o.id ORDER BY o2.id LIMIT 1) x ON true
                   LEFT JOIN kullanici kx ON kx.id = x.kullanici_id
                  WHERE o.tur = 'durum' AND o.ayrinti->>'yeni' = 'onayda'
                    AND ((o.olusturulma AT TIME ZONE 'Europe/Istanbul')::date BETWEEN $1 AND $2
                         OR ((o.olusturulma AT TIME ZONE 'Europe/Istanbul')::date < $1
                             AND (x.olusturulma IS NULL OR (x.olusturulma AT TIME ZONE 'Europe/Istanbul')::date >= $1)))
                    AND {gizli_kosulu}
                  ORDER BY o.olusturulma, o.id"
            ),
            &[&k.bas, &k.son, &bakan],
        )
        .map_err(hata)?
    {
        let hesap: String = r.get(1);
        if !k.kisi(&hesap) {
            continue;
        }
        let zaman: NaiveDateTime = r.get(0);
        let a: Value = r.get(2);
        let belgeler: String = r.get(10);
        let karar: Option<Value> = r.get(11);
        let karar_zamani: Option<NaiveDateTime> = r.get(12);
        let kendisi: Option<bool> = r.get(14);
        // Dönemden sonra verilen karar bu raporda yok sayılır (geçmiş gün raporu o günkü hâli gösterir).
        let karar_sonra = karar_zamani.is_some_and(|z| z.date() > k.son);
        let (karar, karar_zamani) = if karar_sonra { (None, None) } else { (karar, karar_zamani) };
        let devreden = zaman.date() < k.bas;
        let (sonuc, sonuc_etiket) = onay_sonucu(karar.as_ref().and_then(|x| x["yeni"].as_str()), kendisi.unwrap_or(false));
        // Soran kendi sunduğunu geri çektiyse ya da kendisi iptal ettiyse rapora girmez (kullanıcı 15.12.2026: "geri
        // çektiğim soru hâlâ günlük iş raporunda görüntüleniyor"). Onaylayıcının geri göndermesi yazılmaya devam eder.
        if sonuc == "geri_cekildi" || (sonuc == "iptal" && kendisi.unwrap_or(false)) {
            continue;
        }
        let mut notu = a["not"].as_str().unwrap_or("").trim().to_string();
        if notu.is_empty() {
            notu = r.get::<_, String>(9).trim().to_string();
        }
        let dosya: Option<i64> = r.get(5);
        dosyalar.extend(dosya);
        let gorev: i64 = r.get(3);
        // Soru sorarak onaya sunulan iş (is_soru.rs): sorular ve yanıtlar.
        let sorular = crate::is_soru::gorev_sorulari(c, gorev)?;
        let (tur, tur_etiket) = match (sorular.is_empty(), belgeler.is_empty()) {
            (false, _) => ("soru", "Soru"),
            (true, true) => ("is", "İş"),
            (true, false) => ("belge", "Belge"),
        };
        kisiler.entry(hesap).or_default().onaylar.push(json!({
            "tur": tur, "tur_etiket": tur_etiket, "sorular": sorular,
            "gorev": gorev, "baslik": r.get::<_, String>(4), "belgeler": belgeler, "dosya": dosya, "birim": r.get::<_, String>(6),
            "dosya_no": r.get::<_, String>(7), "taraf": r.get::<_, String>(8), "zaman": zaman.format("%d.%m.%Y %H:%M").to_string(),
            "not": sade(&notu), "onaylayici": r.get::<_, String>(15), "devreden": devreden,
            "sonuc": sonuc, "sonuc_etiket": sonuc_etiket,
            "karar_veren": if sonuc == "bekliyor" { String::new() } else { r.get::<_, String>(13) },
            "karar_zamani": karar_zamani.map(|z| z.format("%d.%m.%Y %H:%M").to_string()),
            "karar_notu": karar.as_ref().and_then(|x| x["not"].as_str()).unwrap_or("").trim(),
        }));
    }
    // ── İş Listesi: ertelemeler (onay isteyenler "Onaya sunulanlar"a) ──
    for r in c
        .query(
            &format!(
                "SELECT (e.olusturulma AT TIME ZONE 'Europe/Istanbul'), coalesce(k.hesap_adi, ''), e.eski_tarih, e.yeni_tarih, e.gerekce, e.durum,
                        e.karar_notu, coalesce(kv.ad, ''), g.id, g.baslik, g.dosya_id, g.birim_adi, g.dosya_no, g.taraf_adi,
                        (e.durum = 'bekliyor' OR (e.karar_veren_id IS NOT NULL AND e.karar_veren_id IS DISTINCT FROM e.isteyen_id)),
                        to_char(e.karar_zamani AT TIME ZONE 'Europe/Istanbul', 'DD.MM.YYYY HH24:MI')
                   FROM gorev_erteleme e JOIN gorev g ON g.id = e.gorev_id LEFT JOIN kullanici k ON k.id = e.isteyen_id
                   LEFT JOIN kullanici kv ON kv.id = e.karar_veren_id
                  WHERE ((e.olusturulma AT TIME ZONE 'Europe/Istanbul')::date BETWEEN $1 AND $2
                         OR ((e.olusturulma AT TIME ZONE 'Europe/Istanbul')::date < $1
                             AND (e.durum = 'bekliyor' OR (e.karar_zamani AT TIME ZONE 'Europe/Istanbul')::date >= $1)))
                    AND {gizli_kosulu}
                  ORDER BY e.olusturulma, e.id"
            ),
            &[&k.bas, &k.son, &bakan],
        )
        .map_err(hata)?
    {
        let hesap: String = r.get(1);
        if !k.kisi(&hesap) {
            continue;
        }
        let zaman: NaiveDateTime = r.get(0);
        let durum: String = r.get(5);
        let dosya: Option<i64> = r.get(10);
        dosyalar.extend(dosya);
        let onayli: bool = r.get(14);
        // Önceki günden devreden erteleme yalnız onay isteyense (bekleyen ya da bu dönemde karara bağlanan) gelir.
        let devreden = zaman.date() < k.bas;
        if devreden && !onayli {
            continue;
        }
        let (eski, yeni): (NaiveDate, NaiveDate) = (r.get(2), r.get(3));
        let gerekce = r.get::<_, String>(4).trim().to_string();
        let karar_notu = r.get::<_, String>(6).trim().to_string();
        let kr = kisiler.entry(hesap).or_default();
        if onayli {
            // Onay isteyen erteleme: "Onaya sunulanlar"da (sonuç: onaylandı / reddedildi / bekliyor).
            let (sonuc, sonuc_etiket) = match durum.as_str() {
                "kabul" => ("onaylandi", "Onaylandı"),
                "ret" => ("reddedildi", "Reddedildi"),
                _ => ("bekliyor", "Bekliyor"),
            };
            kr.onaylar.push(json!({
                "tur": "erteleme", "tur_etiket": "Erteleme", "gorev": r.get::<_, i64>(8), "baslik": r.get::<_, String>(9), "belgeler": "",
                "dosya": dosya, "birim": r.get::<_, String>(11), "dosya_no": r.get::<_, String>(12), "taraf": r.get::<_, String>(13),
                "zaman": zaman.format("%d.%m.%Y %H:%M").to_string(),
                "not": format!("Son gün {} → {}{}", gun_metni(eski), gun_metni(yeni), if gerekce.is_empty() { String::new() } else { format!(". {gerekce}") }),
                "onaylayici": "", "sonuc": sonuc, "sonuc_etiket": sonuc_etiket, "devreden": devreden,
                "karar_veren": r.get::<_, String>(7), "karar_zamani": r.get::<_, Option<String>>(15), "karar_notu": karar_notu,
            }));
            continue;
        }
        kr.ertelemeler.push(json!({
            "gorev": r.get::<_, i64>(8), "baslik": r.get::<_, String>(9), "dosya": dosya, "birim": r.get::<_, String>(11),
            "dosya_no": r.get::<_, String>(12), "taraf": r.get::<_, String>(13), "zaman": zaman.format("%d.%m.%Y %H:%M").to_string(),
            "eski": gun_metni(eski), "yeni": gun_metni(yeni), "gerekce": gerekce,
            "durum": durum, "durum_etiket": match durum.as_str() { "kabul" => "Ertelendi", "ret" => "Erteleme reddedildi", _ => "Onay bekliyor" },
            "karar_notu": karar_notu, "karar_veren": r.get::<_, String>(7),
        }));
    }
    // Onaylar zamana göre (işler, belgeler ve ertelemeler karışık gelir).
    for kr in kisiler.values_mut() {
        kr.onaylar.sort_by_key(|o| zaman_sirasi(o["zaman"].as_str().unwrap_or("")));
    }

    // ── Görüşmeler (iletişim notları; görüşmeyi yapan büro kullanıcısıysa onun, değilse notu yazanın raporunda) ──
    for r in c
        .query(
            "SELECT (n.zaman AT TIME ZONE 'Europe/Istanbul'), coalesce(kg.hesap_adi, ky.hesap_adi, ''), n.sekil, n.gorusulen, n.gorusen_ad,
                    n.metin, n.yazan_ad, n.dosya_id, to_char(n.odeme_tarihi, 'DD.MM.YYYY'), n.odeme_tutari::float8, g.baslik, n.telefon
               FROM iletisim_notu n
               LEFT JOIN kullanici kg ON kg.id = n.gorusen_id
               LEFT JOIN kullanici ky ON ky.id = n.yazan_id
               LEFT JOIN gorev g ON g.id = n.gorev_id
              WHERE (n.zaman AT TIME ZONE 'Europe/Istanbul')::date BETWEEN $1 AND $2
              ORDER BY n.zaman, n.id",
            &[&k.bas, &k.son],
        )
        .map_err(hata)?
    {
        let hesap: String = r.get(1);
        if hesap.is_empty() || !k.kisi(&hesap) {
            continue;
        }
        let zaman: NaiveDateTime = r.get(0);
        let sekil: String = r.get(2);
        let dosya: i64 = r.get(7);
        dosyalar.insert(dosya);
        let odeme = r.get::<_, Option<String>>(8).map(|t| json!({"tarih": t, "tutar": r.get::<_, Option<f64>>(9)}));
        kisiler.entry(hesap).or_default().gorusmeler.push(json!({
            "zaman": zaman.format("%d.%m.%Y %H:%M").to_string(), "sekil": sekil,
            "sekil_etiket": crate::icra_iletisim::SEKILLER.iter().find(|(k, _)| *k == sekil).map_or("Diğer", |(_, a)| *a),
            "gorusulen": r.get::<_, String>(3), "gorusen": r.get::<_, String>(4), "metin": sade(&r.get::<_, String>(5)),
            "yazan": r.get::<_, String>(6), "dosya": dosya, "odeme": odeme, "is": r.get::<_, Option<String>>(10),
            "telefon": crate::taraf_telefon::numara_metni(&r.get::<_, String>(11)),
        }));
    }

    // ── Açılan takipler (harç ödendiği anda, ödemeyi yapan oturumun hesabıyla; şema 0050) ──
    let takipler: Vec<(NaiveDateTime, String, String, String, String, Option<f64>)> = c
        .query(
            "SELECT (zaman AT TIME ZONE 'Europe/Istanbul'), hesap, birim_adi, esas_no, taraflar, harc::float8 FROM takip_acilis
              WHERE (zaman AT TIME ZONE 'Europe/Istanbul')::date BETWEEN $1 AND $2 ORDER BY zaman, id",
            &[&k.bas, &k.son],
        )
        .map_err(hata)?
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4), r.get(5)))
        .collect();
    // Yakalanan takiplerin dosyaları ve (daire, no) anahtarları: aşağıda UYAP açılış tarihinden gelenlerle çift sayılmasın
    // diye kişi süzgecinden önce, hepsi.
    let mut yakalanan_dosya: HashSet<i64> = HashSet::new();
    let yakalanan_no: HashSet<(String, String)> = takipler.iter().map(|t| (daire_anahtari(&t.2), t.3.clone())).collect();
    let takipler: Vec<_> = takipler.into_iter().filter(|t| k.kisi(&t.1)).collect();
    if !takipler.is_empty() {
        // Büroya alınmışsa dosyaya bağlanır: esas no + daire adı (UYAP iletisinde "Izmir" / "Icra" yazılabiliyor).
        let nolar: Vec<String> = takipler.iter().map(|t| t.3.clone()).collect();
        let adaylar: Vec<(i64, String, String)> = c
            .query("SELECT d.id, b.ad, d.dosya_no FROM dosya d JOIN birim b ON b.id = d.birim_id WHERE d.dosya_no = ANY($1)", &[&nolar])
            .map_err(hata)?
            .iter()
            .map(|r| (r.get(0), r.get(1), r.get(2)))
            .collect();
        for (zaman, hesap, birim, no, taraflar, harc) in takipler {
            let eslesen: Vec<i64> = adaylar.iter().filter(|(_, b, n)| *n == no && daire_anahtari(b) == daire_anahtari(&birim)).map(|x| x.0).collect();
            let dosya = match eslesen.as_slice() {
                [tek] => Some(*tek),
                // Daire adı bilinmiyorsa yalnız tek eşleşen numara bağlanır.
                [] if birim.trim().is_empty() => match adaylar.iter().filter(|(_, _, n)| *n == no).collect::<Vec<_>>().as_slice() {
                    [tek] => Some(tek.0),
                    _ => None,
                },
                _ => None,
            };
            dosyalar.extend(dosya);
            yakalanan_dosya.extend(dosya);
            kisiler.entry(hesap).or_default().takipler.push(json!({
                "zaman": zaman.format("%d.%m.%Y %H:%M").to_string(), "birim": birim, "dosya_no": no, "taraflar": taraflar,
                "harc": harc, "dosya": dosya,
            }));
        }
    }
    // UYAP açılış tarihi aralıkta olan büro dosyaları da açılan takiptir (kullanıcı kararı 13.12.2026): harcı programın
    // dışından ya da yakalama başlamadan ödenmişse `takip_acilis`te yoktur. Kimin açtığı ve harcı bilinmez; kişisi boş
    // ("Kimin yaptığı bilinmiyor"), bu yüzden yalnız herkesin raporunda.
    if k.kisi("") {
        for r in c
            .query(
                "SELECT d.id, b.ad, d.dosya_no, (d.acilis_tarihi AT TIME ZONE 'Europe/Istanbul') FROM dosya d JOIN birim b ON b.id = d.birim_id
                  WHERE d.acilis_tarihi IS NOT NULL AND (d.acilis_tarihi AT TIME ZONE 'Europe/Istanbul')::date BETWEEN $1 AND $2
                  ORDER BY d.acilis_tarihi, d.yil, d.sira_no, d.id",
                &[&k.bas, &k.son],
            )
            .map_err(hata)?
        {
            let (id, birim, no, zaman): (i64, String, String, NaiveDateTime) = (r.get(0), r.get(1), r.get(2), r.get(3));
            if yakalanan_dosya.contains(&id) || yakalanan_no.contains(&(daire_anahtari(&birim), no.clone())) {
                continue;
            }
            dosyalar.insert(id);
            // UYAP çoğu kez yalnız günü verir: saat 00:00 ise saat yazılmaz.
            let zaman_metni =
                if zaman.time() == chrono::NaiveTime::MIN { zaman.format("%d.%m.%Y").to_string() } else { zaman.format("%d.%m.%Y %H:%M").to_string() };
            kisiler.entry(String::new()).or_default().takipler.push(json!({
                "zaman": zaman_metni, "birim": birim, "dosya_no": no, "taraflar": "", "harc": null, "dosya": id, "kaynak": "uyap_acilis",
            }));
        }
    }

    // ── Programdaki UYAP işleri (işi başlatan hesapla; kendiliğinden çalışan ve eski kayıtlar girmez) ──
    for r in c
        .query(
            "SELECT (baslangic AT TIME ZONE 'Europe/Istanbul'), hesap, tur, kapsam, dosya_id, dosya_sayisi, durum, mesaj,
                    (EXTRACT(EPOCH FROM (coalesce(bitis, now()) - baslangic)) / 60)::float8
               FROM guncelleme_kaydi
              WHERE hesap <> '' AND (baslangic AT TIME ZONE 'Europe/Istanbul')::date BETWEEN $1 AND $2
              ORDER BY baslangic, id",
            &[&k.bas, &k.son],
        )
        .map_err(hata)?
    {
        let hesap: String = r.get(1);
        if !k.kisi(&hesap) {
            continue;
        }
        let zaman: NaiveDateTime = r.get(0);
        let tur: String = r.get(2);
        let durum: String = r.get(6);
        let dosya: Option<i64> = r.get(4);
        dosyalar.extend(dosya);
        kisiler.entry(hesap).or_default().uyap_isleri.push(json!({
            "zaman": zaman.format("%d.%m.%Y %H:%M").to_string(), "tur": tur, "ad": uyap_is_adi(&tur), "kapsam": r.get::<_, String>(3),
            "dosya": dosya, "dosya_sayisi": r.get::<_, Option<i32>>(5), "durum": durum, "durum_etiket": uyap_is_durumu(&durum),
            "mesaj": sade(&r.get::<_, String>(7)), "sure_dk": (r.get::<_, f64>(8) * 10.0).round() / 10.0,
        }));
    }

    // ── Elle yazılan iş kayıtları ──
    for r in c
        .query(
            "SELECT e.id, k.hesap_adi, e.gun, to_char(e.saat, 'HH24:MI'), e.dosya_id, e.metin
               FROM gunluk_is_kaydi e JOIN kullanici k ON k.id = e.kullanici_id
              WHERE e.gun BETWEEN $1 AND $2 ORDER BY e.gun, e.saat NULLS LAST, e.id",
            &[&k.bas, &k.son],
        )
        .map_err(hata)?
    {
        let hesap: String = r.get(1);
        if !k.kisi(&hesap) {
            continue;
        }
        let gun: NaiveDate = r.get(2);
        let saat: Option<String> = r.get(3);
        let dosya: Option<i64> = r.get(4);
        dosyalar.extend(dosya);
        kisiler.entry(hesap).or_default().elle.push(json!({
            "id": r.get::<_, i64>(0), "gun": gun_metni(gun), "saat": saat,
            "zaman": match &saat { Some(s) => format!("{} {s}", gun_metni(gun)), None => gun_metni(gun) },
            "dosya": dosya, "metin": r.get::<_, String>(5),
        }));
    }

    // ── Verilen işler (sade rapor "Patronun talepleri"): başkasının istediği, bu kişinin sorumlu olduğu işler ──
    // Soru sorulan onay işleri "Sorularım"da (onaylar) olduğu için burada yok. Rapor gününden sonra kapanan iş o gün
    // açıktı: "Yapılmadı" görünür.
    for r in c
        .query(
            "SELECT coalesce(ks.hesap_adi, ''), g.id, g.baslik, g.dosya_id, g.birim_adi, g.dosya_no, g.taraf_adi, g.durum,
                    g.son_tarih, to_char(g.son_saat, 'HH24:MI'), g.sonuc, g.sonuc_notu,
                    coalesce(nullif(kt.ad, ''), kt.hesap_adi, ''), g.talep_eden_id IS NOT NULL,
                    to_char(g.olusturulma AT TIME ZONE 'Europe/Istanbul', 'DD.MM.YYYY HH24:MI'),
                    (CASE WHEN g.durum = 'iptal' THEN g.guncelleme ELSE g.tamamlanma END AT TIME ZONE 'Europe/Istanbul')
               FROM gorev g
               JOIN kullanici ks ON ks.id = g.sorumlu_id
               JOIN kullanici kt ON kt.id = coalesce(g.talep_eden_id, g.olusturan_id)
              WHERE kt.id <> g.sorumlu_id AND g.ust_gorev_id IS NULL
                AND NOT EXISTS (SELECT 1 FROM gorev_soru s WHERE s.gorev_id = g.id)
                AND (g.olusturulma AT TIME ZONE 'Europe/Istanbul')::date <= $2
                AND (g.durum IN ('acik', 'devam', 'onayda')
                     OR (CASE WHEN g.durum = 'iptal' THEN g.guncelleme ELSE g.tamamlanma END AT TIME ZONE 'Europe/Istanbul')::date >= $1)
                AND (NOT g.gizli OR ks.hesap_adi = $3)
              ORDER BY g.son_tarih, g.id",
            &[&k.bas, &k.son, &bakan],
        )
        .map_err(hata)?
    {
        let hesap: String = r.get(0);
        if !k.kisi(&hesap) {
            continue;
        }
        let dosya: Option<i64> = r.get(3);
        dosyalar.extend(dosya);
        let mut durum: String = r.get(7);
        let kapanis: Option<NaiveDateTime> = r.get(15);
        // Rapor gününden sonra kapanan iş o gün açıktı.
        if kapanis.is_some_and(|z| z.date() > k.son) {
            durum = "acik".into();
        }
        let son_tarih: NaiveDate = r.get(8);
        let acik = matches!(durum.as_str(), "acik" | "devam");
        let (yapildi, etiket) = match durum.as_str() {
            "tamamlandi" => ("evet", "Yapıldı"),
            "onayda" => ("onayda", "Yapıldı, onay bekliyor"),
            "iptal" => ("iptal", "İptal edildi"),
            _ => ("hayir", "Yapılmadı"),
        };
        kisiler.entry(hesap).or_default().verilen_isler.push(json!({
            "gorev": r.get::<_, i64>(1), "baslik": r.get::<_, String>(2), "dosya": dosya, "birim": r.get::<_, String>(4),
            "dosya_no": r.get::<_, String>(5), "taraf": r.get::<_, String>(6), "durum": durum, "yapildi": yapildi, "etiket": etiket,
            "son_tarih": gun_metni(son_tarih), "son_saat": r.get::<_, Option<String>>(9),
            "gecikme_gun": if acik && son_tarih < k.son { (k.son - son_tarih).num_days() } else { 0 },
            "sonuc": r.get::<_, String>(10), "not": sade(&r.get::<_, String>(11)), "isteyen": r.get::<_, String>(12),
            "elle": r.get::<_, bool>(13), "verilis": r.get::<_, String>(14),
            "kapanis": kapanis.filter(|z| z.date() <= k.son).map(|z| z.format("%d.%m.%Y %H:%M").to_string()),
        }));
    }

    // ── Dosyalar (künye ve UYAP kartı) ──
    let mut dosya_bilgi = serde_json::Map::new();
    if !dosyalar.is_empty() {
        let idler: Vec<i64> = dosyalar.into_iter().collect();
        let borclu_ad = crate::icra_api::ad_sql("t");
        for r in c
            .query(
                &format!(
                    "SELECT d.id, b.ad, d.dosya_no, b.birim_id, d.tur_kod, d.tur, b.turu3, d.durum, d.durum_kod,
                            coalesce((SELECT string_agg({borclu_ad}, ', ' ORDER BY dt.sira, dt.id) FROM dosya_taraf dt JOIN taraf t ON t.id = dt.taraf_id
                                       WHERE dt.dosya_id = d.id AND dt.rol = 'borclu' AND dt.uyapta_gorulmedi IS NULL), ''),
                            coalesce((SELECT string_agg({borclu_ad}, ', ' ORDER BY dt.sira, dt.id) FROM dosya_taraf dt JOIN taraf t ON t.id = dt.taraf_id
                                       WHERE dt.dosya_id = d.id AND dt.rol = 'alacakli' AND dt.uyapta_gorulmedi IS NULL), '')
                       FROM dosya d JOIN birim b ON b.id = d.birim_id WHERE d.id = ANY($1)"
                ),
                &[&idler],
            )
            .map_err(hata)?
        {
            let (birim, no): (String, String) = (r.get(1), r.get(2));
            dosya_bilgi.insert(
                r.get::<_, i64>(0).to_string(),
                json!({"birim": birim, "dosya_no": no, "borclu": r.get::<_, String>(9), "alacakli": r.get::<_, String>(10),
                       "uyap": crate::icra_api::uyap_karti(&r.get::<_, String>(3), &birim, &no, r.get(4), &r.get::<_, String>(5), &r.get::<_, String>(6), &r.get::<_, String>(7), r.get(8))}),
            );
        }
    }

    // ── Özet ve kişiler ──
    let mut genel = Ozet::default();
    let mut liste: Vec<Value> = Vec::new();
    let mut sirali: Vec<(String, KisiRaporu)> = kisiler.into_iter().collect();
    // Gönderen bilinmeyen en sonda; öbürleri ada göre.
    sirali.sort_by_key(|(h, _)| (h.is_empty(), crate::icra_dosyalar::tr_sira_anahtari(&ad(h))));
    for (h, kr) in sirali {
        let o = Ozet::say(&kr);
        genel.ekle(&o);
        liste.push(json!({
            "hesap": h, "ad": ad(&h), "ozet": o.json(),
            "takipler": kr.takipler,
            "talepler": kr.talepler.iter().map(RaporTalebi::json).collect::<Vec<_>>(),
            "gorusmeler": kr.gorusmeler, "onaylar": kr.onaylar, "isler": kr.isler, "uyap_isleri": kr.uyap_isleri, "elle": kr.elle,
            "ertelemeler": kr.ertelemeler, "verilen_isler": kr.verilen_isler,
        }));
    }
    let mut v = json!({
        "bas": k.bas.to_string(), "son": k.son.to_string(), "bas_metin": gun_metni(k.bas), "son_metin": gun_metni(k.son),
        "personel": k.personel, "personel_ad": k.personel.as_deref().map(ad),
        "olusturma": chrono::Local::now().format("%d.%m.%Y %H:%M").to_string(),
        "ozet": genel.json(), "kisiler": liste, "dosyalar": dosya_bilgi, "eksik": eksik,
    });
    avukat_kapsami_uygula(c, &mut v, crate::avukat_veri::istek_kapsami().as_ref())?;
    Ok(v)
}

/// Kişi kaydındaki dosyalı bölümler (avukat kapsamıyla süzülür).
const DOSYALI_BOLUMLER: [&str; 9] = ["takipler", "talepler", "gorusmeler", "onaylar", "isler", "uyap_isleri", "elle", "ertelemeler", "verilen_isler"];

/// Çok avukatlı oturum (14.12.2026): `dosyalar`daki her dosyaya avukat çipleri (`avukatlar`) ve büroda birden çok avukat
/// varsa adları (`avukat`, PDF'te dosya hücresinde) yazılır. `kapsam` verilmişse (yetkisi kısıtlı çalışan) göremeyeceği
/// avukatların dosyalarına ait satırlar rapordan çıkar ve özet yeniden sayılır; hiçbir avukata bağlı olmayan dosyalar
/// ve dosyasız satırlar kalır. Arşivden açılan rapora da uygulanır.
pub fn avukat_kapsami_uygula<C: GenericClient>(c: &mut C, v: &mut Value, kapsam: Option<&crate::avukat_veri::AvukatKapsami>) -> Result<(), String> {
    let la = crate::avukat_veri::ListeAvukatlari::oku(c)?;
    let gorunur = |id: i64| kapsam.is_none_or(|k| crate::avukat_veri::satir_kapsamda(k, &la.dosyanin(id)));
    if let Some(d) = v["dosyalar"].as_object_mut() {
        d.retain(|id, _| id.parse::<i64>().map_or(true, gorunur));
        for (id, x) in d.iter_mut() {
            let idler = id.parse::<i64>().map(|i| la.dosyanin(i)).unwrap_or_default();
            x["avukatlar"] = Value::Array(idler.iter().filter_map(|a| la.cipler.get(a).cloned()).collect());
            x["avukat"] = json!(if la.coklu() { la.adlar(&idler) } else { String::new() });
        }
    }
    if kapsam.is_some_and(|k| !k.hepsi) {
        if let Some(l) = v["kisiler"].as_array_mut() {
            for k in l.iter_mut() {
                for b in DOSYALI_BOLUMLER {
                    if let Some(a) = k[b].as_array_mut() {
                        a.retain(|x| x["dosya"].as_i64().map_or(true, gorunur));
                    }
                }
            }
        }
        if let Some(e) = v["eksik"].as_array_mut() {
            e.retain(|x| x["dosya"].as_i64().map_or(true, gorunur));
        }
        ozet_yeniden(v);
    }
    Ok(())
}

fn durum_etiketi(d: &str) -> &'static str {
    match d {
        "tamamlandi" => "Tamamlandı",
        "onayda" => "Onaya gönderildi",
        "iptal" => "İptal edildi",
        _ => "",
    }
}

fn sonuc_etiketi_is(s: &str) -> &'static str {
    match s {
        "olumlu" => "Olumlu",
        "olumsuz" => "Olumsuz",
        "bekliyor" => "Henüz belli değil",
        _ => "",
    }
}

/// Sayılar.
#[derive(Debug, Default, Clone, PartialEq)]
struct Ozet {
    gonderilen: usize,
    sonuclanan: usize,
    kabul: usize,
    ret: usize,
    kismen: usize,
    elle: usize,
    tamamlanan: usize,
    olumlu: usize,
    olumsuz: usize,
    onaya: usize,
    iptal: usize,
    ertelenen: usize,
    takip: usize,
    gorusme: usize,
    onaylanan: usize,
    onay_bekleyen: usize,
    uyap_is: usize,
    elle_kayit: usize,
}

/// Özet alanları (JSON adı). `suz` arşivden okunan raporu bunlarla yeniden toplar.
const OZET_ALANLARI: &[&str] = &[
    "gonderilen", "sonuclanan", "kabul", "ret", "kismen", "elle", "tamamlanan", "olumlu", "olumsuz", "onaya", "iptal", "ertelenen",
    "takip", "gorusme", "onaylanan", "onay_bekleyen", "uyap_is", "elle_kayit",
];

impl Ozet {
    fn alanlar(&mut self) -> [&mut usize; 18] {
        [
            &mut self.gonderilen, &mut self.sonuclanan, &mut self.kabul, &mut self.ret, &mut self.kismen, &mut self.elle,
            &mut self.tamamlanan, &mut self.olumlu, &mut self.olumsuz, &mut self.onaya, &mut self.iptal, &mut self.ertelenen,
            &mut self.takip, &mut self.gorusme, &mut self.onaylanan, &mut self.onay_bekleyen, &mut self.uyap_is, &mut self.elle_kayit,
        ]
    }

    fn jsondan(v: &Value) -> Ozet {
        let mut o = Ozet::default();
        for (a, x) in OZET_ALANLARI.iter().zip(o.alanlar()) {
            *x = v[*a].as_u64().unwrap_or(0) as usize;
        }
        o
    }

    fn say(kr: &KisiRaporu) -> Ozet {
        let mut o = Ozet::default();
        o.takip = kr.takipler.len();
        o.gorusme = kr.gorusmeler.len();
        o.onaya = kr.onaylar.len();
        o.onaylanan = kr.onaylar.iter().filter(|x| x["sonuc"] == "onaylandi").count();
        o.onay_bekleyen = kr.onaylar.iter().filter(|x| x["sonuc"] == "bekliyor").count();
        o.uyap_is = kr.uyap_isleri.len();
        o.elle_kayit = kr.elle.len();
        for t in &kr.talepler {
            o.gonderilen += usize::from(t.gonderildi);
            if t.sonuclandi {
                o.sonuclanan += 1;
                match t.sonuc_kod.as_str() {
                    "kabul" => o.kabul += 1,
                    "ret" => o.ret += 1,
                    "kismen" => o.kismen += 1,
                    "elle" => o.elle += 1,
                    _ => {}
                }
            }
        }
        for i in &kr.isler {
            match i["durum"].as_str() {
                Some("tamamlandi") => {
                    o.tamamlanan += 1;
                    match i["sonuc"].as_str() {
                        Some("olumlu") => o.olumlu += 1,
                        Some("olumsuz") => o.olumsuz += 1,
                        _ => {}
                    }
                }
                Some("iptal") => o.iptal += 1,
                _ => {}
            }
        }
        o.ertelenen = kr.ertelemeler.len();
        o
    }

    fn ekle(&mut self, b: &Ozet) {
        let mut b = b.clone();
        for (x, y) in self.alanlar().into_iter().zip(b.alanlar()) {
            *x += *y;
        }
    }

    fn json(&self) -> Value {
        let mut o = self.clone();
        Value::Object(OZET_ALANLARI.iter().zip(o.alanlar()).map(|(a, x)| (a.to_string(), json!(*x))).collect())
    }
}

/// Özeti rapordaki satırlardan yeniden sayar (PDF öncesi düzenleme ekranında satır çıkarılınca; 12.12.2026). Eski
/// arşivde `onaylar` yoksa onaya gönderilen işler `isler`deki "onayda"lardır.
pub fn ozet_yeniden(v: &mut Value) {
    let mut toplam = Ozet::default();
    if let Some(l) = v["kisiler"].as_array_mut() {
        for k in l.iter_mut() {
            let say = |ad: &str| k[ad].as_array().map_or(0, Vec::len);
            let mut o = Ozet { takip: say("takipler"), gorusme: say("gorusmeler"), uyap_is: say("uyap_isleri"), elle_kayit: say("elle"),
                               ertelenen: say("ertelemeler"), ..Default::default() };
            for t in k["talepler"].as_array().map(Vec::as_slice).unwrap_or_default() {
                o.gonderilen += usize::from(t["gonderildi"] == json!(true));
                if t["sonuclandi"] == json!(true) {
                    o.sonuclanan += 1;
                    match t["sonuc"]["kod"].as_str() {
                        Some("kabul") => o.kabul += 1,
                        Some("ret") => o.ret += 1,
                        Some("kismen") => o.kismen += 1,
                        Some("elle") => o.elle += 1,
                        _ => {}
                    }
                }
            }
            for i in k["isler"].as_array().map(Vec::as_slice).unwrap_or_default() {
                match i["durum"].as_str() {
                    Some("tamamlandi") => {
                        o.tamamlanan += 1;
                        o.olumlu += usize::from(i["sonuc"] == "olumlu");
                        o.olumsuz += usize::from(i["sonuc"] == "olumsuz");
                    }
                    Some("iptal") => o.iptal += 1,
                    Some("onayda") if !k["onaylar"].is_array() => o.onaya += 1,
                    _ => {}
                }
            }
            if let Some(on) = k["onaylar"].as_array() {
                o.onaya = on.len();
                o.onaylanan = on.iter().filter(|x| x["sonuc"] == "onaylandi").count();
                o.onay_bekleyen = on.iter().filter(|x| x["sonuc"] == "bekliyor").count();
            }
            toplam.ekle(&o);
            k["ozet"] = o.json();
        }
    }
    v["ozet"] = toplam.json();
}

/// Raporu açanın görebileceği hâle getirir: üye yalnız kendi kişi kaydını görür (arşivden açılan rapor için).
pub fn suz(mut v: Value, personel: Option<&str>) -> Value {
    if let (Some(p), Some(l)) = (personel, v["kisiler"].as_array_mut()) {
        l.retain(|k| k["hesap"].as_str() == Some(p));
        let mut o = Ozet::default();
        for k in l.iter() {
            o.ekle(&Ozet::jsondan(&k["ozet"]));
        }
        v["ozet"] = o.json();
        v["personel"] = json!(p);
    }
    v
}

// ── PDF ─────────────────────────────────────────────────────────────────────────────────────────

/// PDF'teki dosya bağlantısının kökü olabilir mi: yalnız http(s) adresi, yol / sorgu / boşluk yok (istemcinin
/// `location.origin`'i). Uygun değilse PDF bağlantısız olur.
pub fn kok_gecerli(kok: &str) -> bool {
    let k = kok.trim();
    let govde = k.strip_prefix("https://").or_else(|| k.strip_prefix("http://"));
    govde.is_some_and(|g| !g.is_empty() && g.len() <= 200 && g.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '[' | ']')))
}

/// Dosyanın PDF bağlantısı: programın sayfası açılınca dosya penceresi açılır (`rapor.js`, `#cu-dosya=<id>`).
pub fn dosya_baglantisi(kok: &str, dosya: i64) -> String {
    format!("{}/#cu-dosya={dosya}", kok.trim().trim_end_matches('/'))
}

/// PDF'teki iş bağlantısı (soru sorulan onay işi): sayfa `#cu-is=<id>`'yi saklar, girişten sonra İş Listesi'nde işi açar.
pub fn is_baglantisi(kok: &str, gorev: i64) -> String {
    format!("{}/#cu-is={gorev}", kok.trim().trim_end_matches('/'))
}

/// PDF'teki dosya bağlantılarının kökü (12.12.2026, kullanıcı: "bağlantıya tıklayınca 127.0.0.1:8800 açılıyor.
/// cokluuyap.com sayfası demiştik"). PDF kimin bilgisayarında açılırsa açılsın aynı adrese gider; sayfa (`webapp/index.html`)
/// `#cu-dosya=<id>`'yi saklar, girişten sonra ya da açık Çoklu UYAP sekmesinde dosya penceresini açar.
pub const BAGLANTI_KOKU: &str = "https://www.cokluuyap.com";

/// PDF'te seçilebilen bölümler (anahtar, ad); sıra PDF'teki sıradır. `talep_metin` ayrı bölüm değil: talepler tablosunda
/// talep ve karar metinleri yazılsın mı.
pub const BOLUMLER: &[(&str, &str)] = &[
    ("ozet", "Özet"),
    ("takip", "Açılan takipler"),
    ("talep", "Talepler"),
    ("talep_metin", "Talep ve karar metinleri"),
    ("gorusme", "Görüşmeler"),
    ("onay", "Onaya sunulanlar"),
    ("tamam", "İş Listesi'nde tamamlanan işler"),
    ("uyap", "Programdaki UYAP işleri"),
    ("elle", "Elle yazılan iş kayıtları"),
    ("ertele", "Ertelenen işler"),
    ("iptal", "İptal edilen işler"),
];

/// İstekteki bölüm seçimi (`bolumler=ozet,talep,…`). Yoksa ya da tanınan hiçbir ad yoksa bütün bölümler.
pub fn bolum_secimi(s: Option<&str>) -> HashSet<&'static str> {
    let secilen: HashSet<&'static str> = s
        .unwrap_or("")
        .split(',')
        .filter_map(|p| BOLUMLER.iter().find(|(k, _)| *k == p.trim()).map(|(k, _)| *k))
        .collect();
    if secilen.is_empty() {
        BOLUMLER.iter().map(|(k, _)| *k).collect()
    } else {
        secilen
    }
}

fn tl(t: f64) -> String {
    let kurus = (t * 100.0).round() as i64;
    let (tam, k) = (kurus / 100, (kurus % 100).abs());
    let s = tam.abs().to_string();
    let mut gruplu = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            gruplu.push('.');
        }
        gruplu.push(c);
    }
    format!("{}{gruplu},{k:02} TL", if tam < 0 { "-" } else { "" })
}

/// Rapordan PDF modeli ([`crate::dosya_pdf`] biçimi). `kok`: bağlantı kökü (geçersizse bağlantı konmaz). `bolumler`:
/// yazılacak bölümler ([`bolum_secimi`]).
/// PDF'te durum renkleri (ekrandaki rapor.js renklerinin basımda okunur koyu tonları; 12.12.2026).
fn durum_rengi(kod: &str) -> Option<&'static str> {
    match kod {
        "kabul" | "onaylandi" | "olumlu" | "bitti" | "tamamlandi" => Some("3D7346"),
        "ret" | "geri" | "reddedildi" | "olumsuz" | "hata" => Some("A23B3B"),
        "kismen" | "bekliyor" => Some("8A6A12"),
        "calisiyor" | "dekont" | "tensip" => Some("2F6A8E"),
        "iptal" | "geri_cekildi" | "elle" => Some("6F6C64"),
        _ => None,
    }
}

/// Renkli hücre (`dosya_pdf` hücresi `{m, r}`); rengi yoksa düz metin.
fn renkli(metin: String, kod: &str) -> Value {
    match durum_rengi(kod) {
        Some(r) if !metin.is_empty() => json!({"m": metin, "r": r}),
        _ => json!(metin),
    }
}

pub fn pdf_modeli(v: &Value, kok: &str, bolumler: &HashSet<&'static str>) -> Value {
    let kok_ok = kok_gecerli(kok);
    let var = |b: &str| bolumler.contains(b);
    let dosyalar = &v["dosyalar"];
    let m = |x: &Value| x.as_str().unwrap_or("").to_string();
    let dosya_hucresi = |id: &Value, birim: &str, no: &str| -> Value {
        let (b, n) = match id.as_i64().map(|i| &dosyalar[i.to_string()]) {
            Some(d) if d.is_object() => (m(&d["birim"]), m(&d["dosya_no"])),
            _ => (birim.to_string(), no.to_string()),
        };
        let mut metin = if b.is_empty() { n } else { format!("{n}\n{b}") };
        // Çok avukatlı oturum: dosyanın avukatı (yalnız birden çok avukat varken yazılır).
        if let Some(av) = id.as_i64().and_then(|i| dosyalar[i.to_string()]["avukat"].as_str()).filter(|a| !a.is_empty()) {
            metin = format!("{metin}\n{av}");
        }
        match id.as_i64().filter(|_| kok_ok) {
            Some(i) => json!({"m": metin, "l": dosya_baglantisi(kok, i)}),
            None => json!(metin),
        }
    };
    // Dosya tarafları: alacaklı ve borçlu (dosya büroda değilse satırdaki taraf adı).
    let taraflar = |id: &Value, yedek: &str| -> String {
        let d = id.as_i64().map(|i| &dosyalar[i.to_string()]);
        let (a, b) = d.map(|d| (m(&d["alacakli"]), m(&d["borclu"]))).unwrap_or_default();
        let mut s = Vec::new();
        if !a.is_empty() {
            s.push(format!("Alacaklı: {a}"));
        }
        if !b.is_empty() {
            s.push(format!("Borçlu: {b}"));
        }
        if s.is_empty() { yedek.to_string() } else { s.join("\n") }
    };
    let tarih = if v["bas"] == v["son"] { m(&v["bas_metin"]) } else { format!("{} – {}", m(&v["bas_metin"]), m(&v["son_metin"])) };
    let kim = v["personel_ad"].as_str().map(str::to_string).unwrap_or_else(|| "Bütün personel".into());
    let mut bloklar: Vec<Value> = Vec::new();
    let o = &v["ozet"];
    let n = |a: &str| o[a].as_u64().unwrap_or(0);
    // Özet: sayı kartları (ekrandaki gibi sıfır olan kart yazılmaz; talep ve tamamlanan iş her zaman), altında ayrıntı.
    if var("ozet") {
        let mut s: Vec<Value> = Vec::new();
        let mut ekle = |b: &str, ad: &str, sayi: u64, hep: bool| {
            if var(b) && (sayi > 0 || hep) {
                s.push(json!([sayi.to_string(), ad]));
            }
        };
        ekle("takip", "Açılan takip", n("takip"), false);
        ekle("talep", "Gönderilen talep", n("gonderilen"), true);
        ekle("talep", "Sonuçlanan talep", n("sonuclanan"), true);
        ekle("gorusme", "Görüşme", n("gorusme"), false);
        ekle("onay", "Onaya sunulan", n("onaya"), false);
        ekle("tamam", "Tamamlanan iş", n("tamamlanan"), true);
        ekle("uyap", "UYAP işi", n("uyap_is"), false);
        ekle("elle", "İş kaydı", n("elle_kayit"), false);
        ekle("ertele", "Ertelenen iş", n("ertelenen"), false);
        ekle("iptal", "İptal edilen iş", n("iptal"), false);
        if !s.is_empty() {
            bloklar.push(json!({"t": "kartlar", "s": s}));
        }
        let mut ayrinti: Vec<String> = Vec::new();
        if var("talep") && n("sonuclanan") > 0 {
            ayrinti.push(format!("Sonuçlanan talepler: kabul {}, ret {}, kısmen kabul {}, elle tamamlanan {}", n("kabul"), n("ret"), n("kismen"), n("elle")));
        }
        if var("onay") && n("onaya") > 0 {
            ayrinti.push(format!("Onaya sunulanlar: onaylanan {}, bekleyen {}", n("onaylanan"), n("onay_bekleyen")));
        }
        if var("tamam") && n("tamamlanan") > 0 {
            ayrinti.push(format!("Tamamlanan işler: olumlu {}, olumsuz {}", n("olumlu"), n("olumsuz")));
        }
        if !ayrinti.is_empty() {
            bloklar.push(json!({"t": "p", "k": true, "m": ayrinti.join("  ·  ")}));
        }
    }
    let kisiler = v["kisiler"].as_array().cloned().unwrap_or_default();
    if kisiler.is_empty() {
        bloklar.push(json!({"t": "p", "m": "Bu aralıkta rapora girecek iş yok."}));
    }
    let dizi = |k: &Value, a: &str| k[a].as_array().cloned().unwrap_or_default();
    for k in &kisiler {
        // Eski arşivlerde onaya gönderilen işler `isler`in içinde (durum "onayda").
        let isler = dizi(k, "isler");
        let onaylar: Vec<Value> = match k["onaylar"].as_array() {
            Some(l) => l.clone(),
            None => isler.iter().filter(|i| i["durum"] == "onayda").cloned().collect(),
        };
        let tamam: Vec<&Value> = isler.iter().filter(|i| i["durum"] == "tamamlandi").collect();
        let iptal: Vec<&Value> = isler.iter().filter(|i| i["durum"] == "iptal").collect();
        let (takipler, talepler, gorusmeler, uyap, elle, ert) =
            (dizi(k, "takipler"), dizi(k, "talepler"), dizi(k, "gorusmeler"), dizi(k, "uyap_isleri"), dizi(k, "elle"), dizi(k, "ertelemeler"));
        let mut kb: Vec<Value> = Vec::new();
        if var("takip") && !takipler.is_empty() {
            kb.push(json!({"t": "h2", "m": "Açılan takipler"}));
            let s: Vec<Value> = takipler
                .iter()
                .map(|t| json!([dosya_hucresi(&t["dosya"], &m(&t["birim"]), &m(&t["dosya_no"])), m(&t["zaman"]),
                                taraflar(&t["dosya"], &m(&t["taraflar"])), t["harc"].as_f64().map(tl).unwrap_or_else(|| if t["kaynak"] == "uyap_acilis" { "Bilinmiyor".into() } else { String::new() })]))
                .collect();
            kb.push(json!({"t": "tablo", "b": ["Dosya", "Zaman", "Taraflar", "Ödenen harç"], "o": [14, 8, 34, 9], "boyut": 7.5, "s": s}));
        }
        if var("talep") && !talepler.is_empty() {
            kb.push(json!({"t": "h2", "m": "Talepler"}));
            let metinli = var("talep_metin");
            let s: Vec<Value> = talepler
                .iter()
                .map(|t| {
                    let is = match (t["gonderildi"].as_bool(), t["sonuclandi"].as_bool()) {
                        (Some(true), Some(true)) => "Gönderildi, sonuçlandı",
                        (Some(true), _) => "Gönderildi",
                        _ => "Sonuçlandı",
                    };
                    let sonuc = if t["sonuc"].is_object() {
                        renkli(format!("{}\n{}", m(&t["sonuc"]["etiket"]), m(&t["sonuc"]["gun"])), t["sonuc"]["kod"].as_str().unwrap_or(""))
                    } else {
                        renkli("Bekleniyor".to_string(), "bekliyor")
                    };
                    let mut satir = vec![dosya_hucresi(&t["dosya"], "", ""), json!(taraflar(&t["dosya"], "")), json!(format!("{}\n{is}", m(&t["tur"]))),
                                         json!(m(&t["gun"])), json!(sonuc)];
                    if metinli {
                        satir.insert(4, json!(m(&t["metin"])));
                        satir.push(json!(m(&t["sonuc"]["metin"])));
                    }
                    json!(satir)
                })
                .collect();
            if metinli {
                kb.push(json!({"t": "tablo", "b": ["Dosya", "Taraflar", "Talep", "Talep günü", "Talebin içeriği", "Sonuç", "Sonuç metni"],
                               "o": [11, 12, 10, 6, 24, 7, 24], "boyut": 7.0, "s": s}));
            } else {
                kb.push(json!({"t": "tablo", "b": ["Dosya", "Taraflar", "Talep", "Talep günü", "Sonuç"], "o": [14, 26, 16, 8, 10], "boyut": 7.5, "s": s}));
            }
        }
        if var("gorusme") && !gorusmeler.is_empty() {
            kb.push(json!({"t": "h2", "m": "Görüşmeler"}));
            let s: Vec<Value> = gorusmeler
                .iter()
                .map(|g| {
                    let mut not = m(&g["metin"]);
                    if g["odeme"].is_object() {
                        let tutar = g["odeme"]["tutar"].as_f64().map(|t| format!(" {}", tl(t))).unwrap_or_default();
                        not.push_str(&format!("\nÖdeme sözü: {}{tutar}", m(&g["odeme"]["tarih"])));
                    }
                    if let Some(i) = g["is"].as_str() {
                        not.push_str(&format!("\nAçılan iş: {i}"));
                    }
                    let kim: Vec<String> =
                        [m(&g["sekil_etiket"]), m(&g["gorusulen"]), m(&g["telefon"])].into_iter().filter(|x| !x.is_empty()).collect();
                    json!([dosya_hucresi(&g["dosya"], "", ""), m(&g["zaman"]), kim.join("\n"), taraflar(&g["dosya"], ""), not])
                })
                .collect();
            kb.push(json!({"t": "tablo", "b": ["Dosya", "Zaman", "Şekil / görüşülen", "Taraflar", "Görüşme notu"], "o": [12, 8, 11, 16, 30], "boyut": 7.5, "s": s}));
        }
        if var("onay") && !onaylar.is_empty() {
            kb.push(json!({"t": "h2", "m": "Onaya sunulanlar"}));
            let s: Vec<Value> = onaylar
                .iter()
                .map(|x| {
                    let ne = match (m(&x["tur_etiket"]), m(&x["belgeler"])) {
                        (t, b) if b.is_empty() => format!("{}{}", if t.is_empty() { String::new() } else { format!("{t}: ") }, m(&x["baslik"])),
                        (t, b) => format!("{t}: {b}"),
                    };
                    let ne = if x["devreden"].as_bool() == Some(true) { format!("{ne}\n(önceki günden)") } else { ne };
                    let sonuc = m(&x["sonuc_etiket"]);
                    let sonuc = if sonuc.is_empty() { "Onaya gönderildi".to_string() } else { sonuc };
                    let karar = [m(&x["karar_veren"]), m(&x["karar_zamani"]), m(&x["karar_notu"])].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n");
                    let mut notu = m(&x["not"]);
                    let sorular = x["sorular"].as_array().map(Vec::as_slice).unwrap_or_default();
                    for (i, q) in sorular.iter().enumerate() {
                        let yanit = match m(&q["cevap"]) {
                            c if c.is_empty() => "Yanıt: (bekliyor)".to_string(),
                            c => format!("Yanıt: {c} ({})", [m(&q["cevaplayan"]), m(&q["zaman"])].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")),
                        };
                        notu.push_str(&format!("{}{}. {}\n{yanit}", if notu.is_empty() { "" } else { "\n\n" }, i + 1, m(&q["soru"])));
                    }
                    // Soru sorulan iş: tıklayınca cokluuyap.com'da iş açılır (yanıt orada yazılır).
                    let ne = match x["gorev"].as_i64().filter(|_| kok_ok && !sorular.is_empty()) {
                        Some(g) => json!({"m": format!("{ne}\nYanıtla / incele"), "l": is_baglantisi(kok, g)}),
                        None => json!(ne),
                    };
                    let kod = x["sonuc"].as_str().filter(|k| !k.is_empty()).unwrap_or("bekliyor");
                    json!([dosya_hucresi(&x["dosya"], &m(&x["birim"]), &m(&x["dosya_no"])), ne, m(&x["zaman"]), notu,
                           renkli(if karar.is_empty() { sonuc } else { format!("{sonuc}\n{karar}") }, kod)])
                })
                .collect();
            kb.push(json!({"t": "tablo", "b": ["Dosya", "Onaya sunulan", "Zaman", "Not", "Sonuç"], "o": [12, 18, 8, 22, 15], "boyut": 7.5, "s": s}));
        }
        let is_satiri = |i: &&Value| -> Value {
            let durum = match m(&i["sonuc_etiketi"]) {
                s if s.is_empty() => m(&i["durum_etiket"]),
                s => format!("{}\n{s}", m(&i["durum_etiket"])),
            };
            let kod = i["sonuc"].as_str().filter(|k| !k.is_empty()).or(i["durum"].as_str()).unwrap_or("");
            json!([dosya_hucresi(&i["dosya"], &m(&i["birim"]), &m(&i["dosya_no"])), m(&i["baslik"]), m(&i["zaman"]), renkli(durum, kod), m(&i["not"]),
                   taraflar(&i["dosya"], &m(&i["taraf"]))])
        };
        if var("tamam") && !tamam.is_empty() {
            kb.push(json!({"t": "h2", "m": "İş Listesi'nde tamamlanan işler"}));
            kb.push(json!({"t": "tablo", "b": ["Dosya", "İş", "Zaman", "Sonuç", "Gerekçe / not", "Taraflar"], "o": [12, 17, 8, 9, 22, 14], "boyut": 7.5,
                           "s": tamam.iter().map(is_satiri).collect::<Vec<_>>()}));
        }
        if var("uyap") && !uyap.is_empty() {
            kb.push(json!({"t": "h2", "m": "Programdaki UYAP işleri"}));
            let s: Vec<Value> = uyap
                .iter()
                .map(|u| {
                    let kapsam = match (m(&u["kapsam"]), u["dosya_sayisi"].as_i64()) {
                        (k, Some(n)) if n > 1 && !k.contains(&n.to_string()) => format!("{k}{}{n} dosya", if k.is_empty() { "" } else { " · " }),
                        (k, _) => k,
                    };
                    let kapsam_hucre = if u["dosya"].is_i64() { dosya_hucresi(&u["dosya"], "", "") } else { json!(kapsam) };
                    json!([m(&u["zaman"]), m(&u["ad"]), kapsam_hucre, renkli(m(&u["durum_etiket"]), u["durum"].as_str().unwrap_or("")), m(&u["mesaj"])])
                })
                .collect();
            kb.push(json!({"t": "tablo", "b": ["Zaman", "İş", "Kapsam", "Durum", "Sonuç"], "o": [8, 16, 16, 7, 30], "boyut": 7.5, "s": s}));
        }
        if var("elle") && !elle.is_empty() {
            kb.push(json!({"t": "h2", "m": "Elle yazılan iş kayıtları"}));
            let s: Vec<Value> = elle
                .iter()
                .map(|e| json!([m(&e["zaman"]), if e["dosya"].is_i64() { dosya_hucresi(&e["dosya"], "", "") } else { json!("") }, m(&e["metin"])]))
                .collect();
            kb.push(json!({"t": "tablo", "b": ["Zaman", "Dosya", "Yapılan iş"], "o": [9, 14, 50], "boyut": 7.5, "s": s}));
        }
        if var("ertele") && !ert.is_empty() {
            kb.push(json!({"t": "h2", "m": "Ertelenen işler"}));
            let s: Vec<Value> = ert
                .iter()
                .map(|e| {
                    let karar = match (m(&e["karar_veren"]), m(&e["karar_notu"])) {
                        (v, n) if v.is_empty() && n.is_empty() => m(&e["durum_etiket"]),
                        (v, n) if n.is_empty() => format!("{} ({v})", m(&e["durum_etiket"])),
                        (v, n) => format!("{} ({v}): {n}", m(&e["durum_etiket"])),
                    };
                    json!([dosya_hucresi(&e["dosya"], &m(&e["birim"]), &m(&e["dosya_no"])), m(&e["baslik"]), m(&e["zaman"]),
                           format!("{} → {}", m(&e["eski"]), m(&e["yeni"])), m(&e["gerekce"]), renkli(karar, e["durum"].as_str().unwrap_or(""))])
                })
                .collect();
            kb.push(json!({"t": "tablo", "b": ["Dosya", "İş", "Zaman", "Son gün", "Gerekçe", "Karar"], "o": [12, 18, 8, 10, 24, 12], "boyut": 7.5, "s": s}));
        }
        if var("iptal") && !iptal.is_empty() {
            kb.push(json!({"t": "h2", "m": "İptal edilen işler"}));
            kb.push(json!({"t": "tablo", "b": ["Dosya", "İş", "Zaman", "Durum", "Not", "Taraflar"], "o": [12, 17, 8, 9, 22, 14], "boyut": 7.5,
                           "s": iptal.iter().map(is_satiri).collect::<Vec<_>>()}));
        }
        if kb.is_empty() {
            continue;
        }
        let ko = &k["ozet"];
        let kn = |a: &str| ko[a].as_u64().unwrap_or(0);
        let mut parca: Vec<String> = Vec::new();
        let mut say = |b: &str, metin: String, sayi: u64| {
            if var(b) && sayi > 0 {
                parca.push(metin);
            }
        };
        say("takip", format!("{} takip açıldı", kn("takip")), kn("takip"));
        say("talep", format!("{} talep gönderildi", kn("gonderilen")), kn("gonderilen"));
        say("talep", format!("{} talep sonuçlandı (kabul {}, ret {})", kn("sonuclanan"), kn("kabul"), kn("ret")), kn("sonuclanan"));
        say("gorusme", format!("{} görüşme", kn("gorusme")), kn("gorusme"));
        say("onay", format!("{} onaya sunuldu", kn("onaya")), kn("onaya"));
        say("tamam", format!("{} iş tamamlandı (olumlu {}, olumsuz {})", kn("tamamlanan"), kn("olumlu"), kn("olumsuz")), kn("tamamlanan"));
        say("uyap", format!("{} UYAP işi", kn("uyap_is")), kn("uyap_is"));
        say("elle", format!("{} iş kaydı", kn("elle_kayit")), kn("elle_kayit"));
        say("ertele", format!("{} iş ertelendi", kn("ertelenen")), kn("ertelenen"));
        bloklar.push(json!({"t": "h1", "m": m(&k["ad"])}));
        if !parca.is_empty() {
            bloklar.push(json!({"t": "p", "k": true, "m": parca.join(" · ")}));
        }
        bloklar.extend(kb);
    }
    let eksik = v["eksik"].as_array().map_or(0, Vec::len);
    if eksik > 0 && var("talep") && var("talep_metin") {
        bloklar.push(json!({"t": "p", "k": true, "m": format!(
            "{eksik} talebin ya da kararın metni UYAP'tan alınmadığı için yazılamadı (raporda talep adı ve sonuç görünür).")}));
    }
    // PDF öncesi düzenleme ekranında satır çıkarıldıysa ya da metin değiştirildiyse (kullanıcı kararı 12.12.2026: iz kalsın).
    let (cikan, degisen) = (v["duzenleme"]["cikan"].as_u64().unwrap_or(0), v["duzenleme"]["degisen"].as_u64().unwrap_or(0));
    if cikan + degisen > 0 {
        let parca: Vec<String> = [(cikan, "satır çıkarıldı"), (degisen, "metin değiştirildi")]
            .into_iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, s)| format!("{n} {s}"))
            .collect();
        bloklar.push(json!({"t": "p", "k": true, "m": format!("Bu rapor hazırlayan tarafından düzenlendi: {}.", parca.join(", "))}));
    }
    if kok_ok {
        bloklar.push(json!({"t": "p", "k": true, "m": format!(
            "Dosya numaraları bağlantıdır: {} adresinde dosyanın penceresini açar; soru sorulan onay işlerindeki \"Yanıtla / incele\" işi açar (Çoklu UYAP'a giriş yapılmış olmalı).",
            kok.trim().trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/'))}));
    }
    json!({
        "ust": "Çoklu UYAP · Günlük İş Raporu",
        "baslik": format!("Günlük İş Raporu · {tarih}"),
        "alt": format!("{kim} · Hazırlanma: {}{}", m(&v["olusturma"]), if v["arsiv"] == json!(true) { " (gün sonu arşivi)" } else { "" }),
        "dosya_adi": format!("Gunluk_Is_Raporu_{}", m(&v["bas"])),
        "sayfa_alti": format!("Günlük İş Raporu {tarih}"),
        "bloklar": bloklar,
    })
}

/// Raporun PDF'i.
pub fn pdf(v: &Value, kok: &str, bolumler: &HashSet<&'static str>) -> Result<Vec<u8>, String> {
    crate::dosya_pdf::uret(&pdf_modeli(v, kok, bolumler))
}

// ── Sade rapor (15.12.2026) ─────────────────────────────────────────────────────────────────────
// Kullanıcının patronu: "Çok karışık bu liste. Olması gereken: 1) Kaç dosya aradın 2) Benim taleplerim, yapıldı
// yapılmadı 3) Senin taleplerin (sorular), yapıldı yapılmadı … Dosya alacaklısı borçlusu yazman gerekiyor." Her
// satırda alacaklı ve borçlu yazar; terim ve kod yok. Veri ayrıntılı raporla aynıdır (`rapor`).

/// Sade raporun bir kişi için üç bölümü: (aranan görüşmeler dosyaya göre, verilen işler, sorular / onaya sunulanlar).
/// Verilen işler arasında olan onay işi "Sorularım"da tekrar yazılmaz.
pub fn sade_bolumler(k: &Value) -> (Vec<(Value, Vec<Value>)>, Vec<Value>, Vec<Value>) {
    let dizi = |a: &str| k[a].as_array().cloned().unwrap_or_default();
    let mut aramalar: Vec<(Value, Vec<Value>)> = Vec::new();
    for g in dizi("gorusmeler") {
        match aramalar.iter_mut().find(|(d, _)| *d == g["dosya"]) {
            Some((_, l)) => l.push(g),
            None => aramalar.push((g["dosya"].clone(), vec![g])),
        }
    }
    let verilen = dizi("verilen_isler");
    let isler: HashSet<i64> = verilen.iter().filter_map(|x| x["gorev"].as_i64()).collect();
    let sorular: Vec<Value> = dizi("onaylar").into_iter().filter(|o| o["gorev"].as_i64().is_none_or(|g| !isler.contains(&g))).collect();
    (aramalar, verilen, sorular)
}

/// Bir görüşmenin sade cümlesi: "Telefon · Ahmet Yılmaz: … Ödeme sözü 20.12.2026, 5.000,00 TL".
pub fn gorusme_cumlesi(g: &Value) -> String {
    let m = |x: &Value| x.as_str().unwrap_or("").trim().to_string();
    let mut s = m(&g["sekil_etiket"]);
    let kim = m(&g["gorusulen"]);
    if !kim.is_empty() {
        s = format!("{s} · {kim}");
    }
    let metin = m(&g["metin"]);
    if !metin.is_empty() {
        s = format!("{s}: {metin}");
    }
    if g["odeme"].is_object() {
        let mut o = "Ödeme sözü".to_string();
        if let Some(t) = g["odeme"]["tarih"].as_str() {
            o = format!("{o} {t}");
        }
        if let Some(t) = g["odeme"]["tutar"].as_f64() {
            o = format!("{o}, {}", tl(t));
        }
        s = format!("{s}. {o}");
    }
    s
}

/// Sade raporun PDF modeli.
pub fn sade_pdf_modeli(v: &Value, kok: &str) -> Value {
    let kok_ok = kok_gecerli(kok);
    let dosyalar = &v["dosyalar"];
    let m = |x: &Value| x.as_str().unwrap_or("").trim().to_string();
    // Dosya: alacaklı, borçlu, altında birim ve esas no (bağlantı).
    let dosya_hucresi = |id: &Value, birim: &str, no: &str, yedek_taraf: &str| -> Value {
        let d = id.as_i64().map(|i| &dosyalar[i.to_string()]).filter(|d| d.is_object());
        let (b, n, a, br) = match d {
            Some(d) => (m(&d["birim"]), m(&d["dosya_no"]), m(&d["alacakli"]), m(&d["borclu"])),
            None => (birim.to_string(), no.to_string(), String::new(), String::new()),
        };
        let mut satir: Vec<String> = Vec::new();
        if !a.is_empty() {
            satir.push(format!("Alacaklı: {a}"));
        }
        if !br.is_empty() {
            satir.push(format!("Borçlu: {br}"));
        }
        if satir.is_empty() && !yedek_taraf.is_empty() {
            satir.push(yedek_taraf.to_string());
        }
        let kunye = [b, n].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        if !kunye.is_empty() {
            satir.push(kunye);
        }
        if satir.is_empty() {
            satir.push("Dosyasız".into());
        }
        match id.as_i64().filter(|_| kok_ok) {
            Some(i) => json!({"m": satir.join("\n"), "l": dosya_baglantisi(kok, i)}),
            None => json!(satir.join("\n")),
        }
    };
    let tarih = if v["bas"] == v["son"] { m(&v["bas_metin"]) } else { format!("{} – {}", m(&v["bas_metin"]), m(&v["son_metin"])) };
    let kim = v["personel_ad"].as_str().map(str::to_string).unwrap_or_else(|| "Bütün personel".into());
    let mut bloklar: Vec<Value> = Vec::new();
    let kisiler = v["kisiler"].as_array().cloned().unwrap_or_default();
    let mut yazilan = 0;
    for k in &kisiler {
        let (aramalar, verilen, sorular) = sade_bolumler(k);
        if aramalar.is_empty() && verilen.is_empty() && sorular.is_empty() {
            continue;
        }
        yazilan += 1;
        let gorusme: usize = aramalar.iter().map(|(_, l)| l.len()).sum();
        let yapildi = verilen.iter().filter(|x| x["yapildi"] == "evet" || x["yapildi"] == "onayda").count();
        let yapilmadi = verilen.iter().filter(|x| x["yapildi"] == "hayir").count();
        let yanitli = sorular.iter().filter(|x| x["sonuc"] != "bekliyor").count();
        bloklar.push(json!({"t": "h1", "m": m(&k["ad"])}));
        bloklar.push(json!({"t": "kartlar", "s": [
            [aramalar.len().to_string(), "Aranan dosya"],
            [yapildi.to_string(), "Yapılan iş"],
            [yapilmadi.to_string(), "Yapılmayan iş"],
            [(sorular.len() - yanitli).to_string(), "Yanıt bekleyen"],
        ]}));
        // 1) Aranan dosyalar
        bloklar.push(json!({"t": "h2", "m": format!("1) Aranan dosyalar: {} dosya, {} görüşme", aramalar.len(), gorusme)}));
        if aramalar.is_empty() {
            bloklar.push(json!({"t": "p", "m": "Görüşme yok."}));
        } else {
            let s: Vec<Value> = aramalar
                .iter()
                .map(|(d, l)| {
                    let ilk = &l[0];
                    let ne: Vec<String> = l.iter().map(|g| format!("{} {}", m(&g["zaman"]).split(' ').nth(1).unwrap_or(""), gorusme_cumlesi(g)).trim().to_string()).collect();
                    json!([dosya_hucresi(d, "", "", ""), ne.join("\n"), m(&ilk["gorusen"])])
                })
                .collect();
            bloklar.push(json!({"t": "tablo", "b": ["Dosya", "Görüşme", "Görüşen"], "o": [26, 52, 10], "boyut": 7.5, "s": s}));
        }
        // 2) Patronun talepleri
        bloklar.push(json!({"t": "h2", "m": format!("2) Verilen işler: {yapildi} yapıldı, {yapilmadi} yapılmadı")}));
        if verilen.is_empty() {
            bloklar.push(json!({"t": "p", "m": "Verilen iş yok."}));
        } else {
            let s: Vec<Value> = verilen
                .iter()
                .map(|x| {
                    let kod = match x["yapildi"].as_str() { Some("evet") => "tamamlandi", Some("onayda") => "calisiyor", Some("iptal") => "iptal", _ => "ret" };
                    let mut ayrinti = format!("İsteyen: {} · Son gün: {}", m(&x["isteyen"]), m(&x["son_tarih"]));
                    if let Some(g) = x["gecikme_gun"].as_i64().filter(|g| *g > 0) {
                        ayrinti = format!("{ayrinti} ({g} gün gecikti)");
                    }
                    if !m(&x["not"]).is_empty() {
                        ayrinti = format!("{ayrinti}\nNot: {}", m(&x["not"]));
                    }
                    json!([dosya_hucresi(&x["dosya"], &m(&x["birim"]), &m(&x["dosya_no"]), &m(&x["taraf"])), m(&x["baslik"]), renkli(m(&x["etiket"]), kod), ayrinti])
                })
                .collect();
            bloklar.push(json!({"t": "tablo", "b": ["Dosya", "İş", "Durum", "Ayrıntı"], "o": [24, 24, 12, 28], "boyut": 7.5, "s": s}));
        }
        // 3) Sorularım
        bloklar.push(json!({"t": "h2", "m": format!("3) Sorularım / onaya sunduklarım: {yanitli} yanıtlandı, {} bekliyor", sorular.len() - yanitli)}));
        if sorular.is_empty() {
            bloklar.push(json!({"t": "p", "m": "Soru yok."}));
        } else {
            let s: Vec<Value> = sorular
                .iter()
                .map(|o| {
                    let mut soru = m(&o["baslik"]);
                    let mut yanit: Vec<String> = Vec::new();
                    for q in o["sorular"].as_array().map(Vec::as_slice).unwrap_or_default() {
                        soru = format!("{soru}\n• {}", m(&q["soru"]));
                        if !m(&q["cevap"]).is_empty() {
                            yanit.push(format!("• {}", m(&q["cevap"])));
                        }
                    }
                    if !m(&o["karar_notu"]).is_empty() {
                        yanit.push(m(&o["karar_notu"]));
                    }
                    let mut durum = m(&o["sonuc_etiket"]);
                    if o["devreden"] == json!(true) {
                        durum = format!("{durum}\n(soruldu: {})", m(&o["zaman"]).split(' ').next().unwrap_or(""));
                    }
                    json!([dosya_hucresi(&o["dosya"], &m(&o["birim"]), &m(&o["dosya_no"]), &m(&o["taraf"])), soru, renkli(durum, &m(&o["sonuc"])), yanit.join("\n")])
                })
                .collect();
            bloklar.push(json!({"t": "tablo", "b": ["Dosya", "Soru", "Durum", "Yanıt"], "o": [24, 28, 12, 24], "boyut": 7.5, "s": s}));
        }
    }
    if yazilan == 0 {
        bloklar.push(json!({"t": "p", "m": "Bu aralıkta rapora girecek görüşme, verilen iş ya da soru yok."}));
    }
    json!({
        "ust": "Çoklu UYAP · Günlük Rapor (sade)",
        "baslik": format!("Günlük Rapor · {tarih}"),
        "alt": format!("{kim} · Hazırlanma: {}{}", m(&v["olusturma"]), if v["arsiv"] == json!(true) { " (gün sonu arşivi)" } else { "" }),
        "dosya_adi": format!("Gunluk_Rapor_Sade_{}", m(&v["bas"])),
        "sayfa_alti": format!("Günlük Rapor (sade) {tarih}"),
        "bloklar": bloklar,
    })
}

/// Sade raporun PDF'i.
pub fn sade_pdf(v: &Value, kok: &str) -> Result<Vec<u8>, String> {
    crate::dosya_pdf::uret(&sade_pdf_modeli(v, kok))
}

// ── Elle yazılan iş kaydı ───────────────────────────────────────────────────────────────────────

/// Elle iş kaydı en çok bu kadar gün geriye yazılabilir.
pub const ELLE_GERI_GUN: i64 = 7;

/// Elle iş kaydı ekler (`{gun: "YYYY-MM-DD", saat?: "SS:DD", dosya?: id, metin}`); kişi oturumdan. Döner: `{id}`.
pub fn elle_ekle<C: GenericClient>(c: &mut C, hesap: &str, g: &Value, bugun: NaiveDate) -> Result<Value, String> {
    let kisi = crate::is_api::kisi_getir(c, hesap)?;
    let gun = g["gun"].as_str().filter(|s| !s.trim().is_empty()).map(|s| crate::icra_veri::tarih::gun_coz(s).ok_or("Gün anlaşılamadı.")).transpose()?.unwrap_or(bugun);
    if gun > bugun {
        return Err("İleri bir güne iş kaydı yazılamaz.".into());
    }
    if (bugun - gun).num_days() > ELLE_GERI_GUN {
        return Err(format!("İş kaydı en çok {ELLE_GERI_GUN} gün geriye yazılabilir."));
    }
    let saat = match g["saat"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => Some(chrono::NaiveTime::parse_from_str(s, "%H:%M").map_err(|_| "Saat SS:DD biçiminde olmalı.".to_string())?),
        None => None,
    };
    let metin = g["metin"].as_str().unwrap_or("").trim().to_string();
    if metin.is_empty() {
        return Err("Yapılan işi yazın.".into());
    }
    if metin.chars().count() > 4000 {
        return Err("İş kaydı en çok 4000 karakter olabilir.".into());
    }
    let dosya = g["dosya"].as_i64().filter(|d| *d > 0);
    if let Some(d) = dosya {
        if c.query_opt("SELECT 1 FROM dosya WHERE id = $1", &[&d]).map_err(hata)?.is_none() {
            return Err("Dosya bulunamadı.".into());
        }
    }
    let id: i64 = c
        .query_one(
            "INSERT INTO gunluk_is_kaydi (kullanici_id, gun, saat, dosya_id, metin) VALUES ($1, $2, $3, $4, $5) RETURNING id",
            &[&kisi.id, &gun, &saat, &dosya, &metin],
        )
        .map_err(hata)?
        .get(0);
    Ok(json!({"id": id}))
}

/// Elle iş kaydını siler: yalnız kendi kaydı.
pub fn elle_sil<C: GenericClient>(c: &mut C, hesap: &str, id: i64) -> Result<Value, String> {
    let kisi = crate::is_api::kisi_getir(c, hesap)?;
    let n = c.execute("DELETE FROM gunluk_is_kaydi WHERE id = $1 AND kullanici_id = $2", &[&id, &kisi.id]).map_err(hata)?;
    if n == 0 {
        return Err("Kayıt bulunamadı ya da size ait değil.".into());
    }
    Ok(json!({"silindi": id}))
}

// ── Gün sonu arşivi ─────────────────────────────────────────────────────────────────────────────

const AYAR: &str = "gunluk_rapor";
/// Arşivin varsayılan saati (kullanıcıya önerilen: 18:30).
pub const ARSIV_SAATI: &str = "18:30";
/// Program kapalıyken geçen günlerin arşivi en çok bu kadar geriye tamamlanır.
const ARSIV_GERI_GUN: i64 = 7;

/// Büro ayarı: arşiv saati ("SS:DD").
pub fn arsiv_saati<C: GenericClient>(c: &mut C) -> Result<chrono::NaiveTime, String> {
    let d: Option<Value> = c.query_opt("SELECT deger FROM buro_ayar WHERE anahtar = $1", &[&AYAR]).map_err(hata)?.map(|r| r.get(0));
    let s = d.as_ref().and_then(|d| d["arsiv_saati"].as_str()).unwrap_or(ARSIV_SAATI).to_string();
    chrono::NaiveTime::parse_from_str(&s, "%H:%M").or_else(|_| chrono::NaiveTime::parse_from_str(ARSIV_SAATI, "%H:%M")).map_err(hata)
}

pub fn arsiv_saati_yaz<C: GenericClient>(c: &mut C, saat: &str) -> Result<Value, String> {
    let t = chrono::NaiveTime::parse_from_str(saat.trim(), "%H:%M").map_err(|_| "Saat SS:DD biçiminde olmalı (ör. 18:30).".to_string())?;
    let s = t.format("%H:%M").to_string();
    c.execute(
        "INSERT INTO buro_ayar (anahtar, deger) VALUES ($1, $2) ON CONFLICT (anahtar) DO UPDATE SET deger = EXCLUDED.deger, guncellendi = now()",
        &[&AYAR, &json!({"arsiv_saati": s})],
    )
    .map_err(hata)?;
    Ok(json!({"arsiv_saati": s}))
}

/// Bir günün raporunu arşivler (bütün personel; özel işler hariç). UYAP'a istek atmaz.
pub fn arsivle<C: GenericClient>(c: &mut C, gun: NaiveDate, bugun: NaiveDate) -> Result<(), String> {
    let k = Kapsam { bas: gun, son: gun, personel: None, bakan: None };
    let v = rapor(c, &k, bugun)?;
    c.execute(
        "INSERT INTO gunluk_rapor_arsiv (gun, veri) VALUES ($1, $2) ON CONFLICT (gun) DO UPDATE SET veri = EXCLUDED.veri, olusturma = now()",
        &[&gun, &v],
    )
    .map_err(hata)?;
    Ok(())
}

/// Arşivlenmesi gereken günler: arşiv saati geçmişse bugün, ayrıca son [`ARSIV_GERI_GUN`] günde arşivi olmayan iş
/// günleri (program o saatte kapalıydı). Hafta sonu yalnız o gün iş yapılmışsa arşivlenir (arşivleyen bakar).
pub fn arsivlenecek_gunler<C: GenericClient>(c: &mut C, simdi: NaiveDateTime) -> Result<Vec<NaiveDate>, String> {
    let saat = arsiv_saati(c)?;
    let bugun = simdi.date();
    let ilk = bugun - chrono::Duration::days(ARSIV_GERI_GUN);
    let olan: HashSet<NaiveDate> =
        c.query("SELECT gun FROM gunluk_rapor_arsiv WHERE gun >= $1", &[&ilk]).map_err(hata)?.iter().map(|r| r.get(0)).collect();
    let mut out = Vec::new();
    let mut g = ilk;
    while g <= bugun {
        let vakti = g < bugun || simdi.time() >= saat;
        if vakti && !olan.contains(&g) {
            out.push(g);
        }
        g += chrono::Duration::days(1);
    }
    Ok(out)
}

/// Eksik arşivleri tamamlar (program açıkken dakikada bir çağrılır; iş yoksa yalnız bir sorgu). İşsiz gün de yazılır
/// (her dakika yeniden hesaplanmasın) ama arşiv listesinde görünmez. Döner: arşivlenen gün sayısı.
pub fn arsivleri_tamamla<C: GenericClient>(c: &mut C, simdi: NaiveDateTime) -> Result<usize, String> {
    let mut n = 0;
    for g in arsivlenecek_gunler(c, simdi)? {
        let k = Kapsam { bas: g, son: g, personel: None, bakan: None };
        let v = rapor(c, &k, simdi.date())?;
        c.execute(
            "INSERT INTO gunluk_rapor_arsiv (gun, veri) VALUES ($1, $2) ON CONFLICT (gun) DO UPDATE SET veri = EXCLUDED.veri, olusturma = now()",
            &[&g, &v],
        )
        .map_err(hata)?;
        n += 1;
    }
    Ok(n)
}

static ARSIV_BASLADI: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Gün sonu arşivinin döngüsünü bir kez başlatır (ofis paylaşımı başlayınca; yalnız paylaşan bilgisayar yazar).
/// Dakikada bir eksik arşivlere bakar; UYAP'a istek atmaz.
pub fn arsiv_baslat() {
    if ARSIV_BASLADI.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    tokio::spawn(async {
        let mut bekle = std::time::Duration::from_secs(90);
        loop {
            tokio::time::sleep(bekle).await;
            bekle = std::time::Duration::from_secs(60);
            if !crate::veritabani::hazir() {
                continue;
            }
            let sonuc = tokio::task::spawn_blocking(|| -> Result<usize, String> {
                let mut c = crate::veritabani::baglanti()?;
                arsivleri_tamamla(&mut *c, chrono::Local::now().naive_local())
            })
            .await;
            match sonuc {
                Ok(Ok(0)) => {}
                Ok(Ok(n)) => println!("[RAPOR] Günlük iş raporu: {n} gün arşivlendi."),
                Ok(Err(e)) => {
                    println!("[RAPOR] Günlük iş raporu arşivlenemedi: {e}");
                    bekle = std::time::Duration::from_secs(600);
                }
                Err(e) => println!("[RAPOR] Günlük iş raporu arşivlenemedi: {e}"),
            }
        }
    });
}

/// Arşivdeki günler (yeniden eskiye) ve sayıları.
pub fn arsiv_listesi<C: GenericClient>(c: &mut C, personel: Option<&str>) -> Result<Value, String> {
    let l: Vec<Value> = c
        .query("SELECT gun, veri, to_char(olusturma AT TIME ZONE 'Europe/Istanbul', 'DD.MM.YYYY HH24:MI') FROM gunluk_rapor_arsiv
          WHERE jsonb_array_length(coalesce(veri->'kisiler', '[]'::jsonb)) > 0 ORDER BY gun DESC LIMIT 400", &[])
        .map_err(hata)?
        .iter()
        .map(|r| {
            let gun: NaiveDate = r.get(0);
            let v = suz(r.get(1), personel);
            json!({"gun": gun.to_string(), "gun_metin": gun_metni(gun), "ozet": v["ozet"], "olusturma": r.get::<_, String>(2)})
        })
        .collect();
    Ok(json!({"gunler": l, "arsiv_saati": arsiv_saati(c)?.format("%H:%M").to_string()}))
}

/// Arşivlenmiş günün raporu (raporu açanın görebileceği kadarı).
pub fn arsiv_oku<C: GenericClient>(c: &mut C, gun: NaiveDate, personel: Option<&str>) -> Result<Option<Value>, String> {
    let v: Option<Value> = c.query_opt("SELECT veri FROM gunluk_rapor_arsiv WHERE gun = $1", &[&gun]).map_err(hata)?.map(|r| r.get(0));
    Ok(v.map(|mut v| {
        v["arsiv"] = json!(true);
        suz(v, personel)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kapsam_okuma() {
        let bugun = NaiveDate::from_ymd_opt(2026, 12, 9).unwrap();
        let q = |l: &[(&str, &str)]| l.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<HashMap<_, _>>();
        let k = Kapsam::oku(&q(&[]), bugun).unwrap();
        assert_eq!((k.bas, k.son, k.personel), (bugun, bugun, None));
        let k = Kapsam::oku(&q(&[("bas", "2026-12-01"), ("son", "2026-12-05"), ("personel", " a@b ")]), bugun).unwrap();
        assert_eq!((k.bas.day(), k.son.day(), k.personel.as_deref()), (1, 5, Some("a@b")));
        assert!(Kapsam::oku(&q(&[("bas", "2026-12-05"), ("son", "2026-12-01")]), bugun).is_err());
        assert!(Kapsam::oku(&q(&[("bas", "2026-10-01"), ("son", "2026-12-01")]), bugun).is_err(), "en çok 31 gün");
        assert!(k.icinde(Some(NaiveDate::from_ymd_opt(2026, 12, 5).unwrap())) && !k.icinde(Some(NaiveDate::from_ymd_opt(2026, 12, 6).unwrap())));
        assert!(k.kisi("a@b") && !k.kisi("c@d"));
    }

    #[test]
    fn metin_sadelesir_ve_kisalir() {
        assert_eq!(sade("  a \n\n b\tc "), "a b c");
        let uzun = "x ".repeat(METIN_SINIRI);
        assert_eq!(sade(&uzun).chars().count(), METIN_SINIRI + 1);
    }

    #[test]
    fn pdf_baglanti_koku() {
        assert!(kok_gecerli("https://127.0.0.1:8800") && kok_gecerli("https://cokluuyap.com") && kok_gecerli("http://[::1]:8800"));
        assert!(!kok_gecerli("javascript:alert(1)") && !kok_gecerli("https://a.com/yol") && !kok_gecerli("https://a.com?x=1") && !kok_gecerli(""));
        assert_eq!(dosya_baglantisi("https://cokluuyap.com/", 42), "https://cokluuyap.com/#cu-dosya=42");
    }

    /// PDF: özet, kişi başlığı, tablolar; dosya numarası bağlantı (PDF'te /Link). Kök geçersizse bağlantı yok.
    #[test]
    fn pdfte_dosyanin_avukati() {
        // Çok avukatlı oturum: `dosyalar.<id>.avukat` doluysa dosya hücresinde avukat adı da yazılır.
        let v = json!({
            "bas": "2026-12-14", "son": "2026-12-14", "bas_metin": "14.12.2026", "son_metin": "14.12.2026", "personel_ad": null,
            "olusturma": "14.12.2026 18:30", "ozet": {"tamamlanan": 1},
            "dosyalar": {"7": {"birim": "Ankara 1. İcra Dairesi", "dosya_no": "2026/5", "borclu": "", "alacakli": "", "avukat": "Av. Banu Er"}},
            "kisiler": [{"hesap": "a@b", "ad": "Ayşe", "ozet": {"tamamlanan": 1}, "takipler": [], "talepler": [], "gorusmeler": [], "onaylar": [],
                "isler": [{"dosya": 7, "baslik": "Banka cevabı", "zaman": "14.12.2026 10:00", "durum": "tamamlandi", "durum_etiket": "Tamamlandı", "not": ""}],
                "uyap_isleri": [], "elle": [], "ertelemeler": []}],
            "eksik": [],
        });
        let m = pdf_modeli(&v, "", &bolum_secimi(None)).to_string();
        assert!(m.contains("2026/5\\nAnkara 1. İcra Dairesi\\nAv. Banu Er"), "{m}");
    }

    #[test]
    fn rapordan_pdf() {
        let v = json!({
            "bas": "2026-12-09", "son": "2026-12-09", "bas_metin": "09.12.2026", "son_metin": "09.12.2026", "personel_ad": null,
            "olusturma": "09.12.2026 18:30", "ozet": {"gonderilen": 1, "ret": 1, "sonuclanan": 1},
            "dosyalar": {"7": {"birim": "Ankara 1. İcra Dairesi", "dosya_no": "2026/5", "borclu": "ÖRNEK BORÇLU", "alacakli": "ÖRNEK BANKA A.Ş."}},
            "kisiler": [{"hesap": "a@b", "ad": "Ayşe Personel", "ozet": {"gonderilen": 1, "takip": 1, "gorusme": 1},
                "takipler": [{"zaman": "09.12.2026 09:10", "birim": "İzmir 10. İcra Dairesi", "dosya_no": "2026/10552", "taraflar": "YENİ ALACAKLI - YENİ BORÇLU", "harc": 1407.75, "dosya": null}],
                "talepler": [{"dosya": 7, "tur": "Genel Talebi", "gun": "09.12.2026", "gonderildi": true, "sonuclandi": true, "metin": "Haczin kaldırılmasını talep ederim.",
                              "sonuc": {"kod": "ret", "etiket": "Ret", "gun": "09.12.2026", "metin": "Talebin reddine karar verildi."}}],
                "gorusmeler": [{"dosya": 7, "zaman": "09.12.2026 11:00", "sekil_etiket": "Telefon", "gorusulen": "Borçlu", "telefon": "0532 123 45 67", "metin": "Ay sonunda ödeyecek.",
                                "odeme": {"tarih": "31.12.2026", "tutar": 5000.0}, "is": null}],
                "onaylar": [{"tur": "belge", "tur_etiket": "Belge", "baslik": "Belge onayı: Haciz ihbarnamesi", "belgeler": "Haciz ihbarnamesi", "dosya": 7,
                             "zaman": "09.12.2026 12:00", "not": "Kontrol eder misiniz?", "sonuc": "onaylandi", "sonuc_etiket": "Onaylandı", "karar_veren": "Patron"},
                            {"tur": "soru", "tur_etiket": "Soru", "baslik": "Haciz için onay", "gorev": 55, "dosya": 7, "zaman": "09.12.2026 14:00", "not": "Araç haczi.",
                             "sorular": [{"soru": "Haciz konsun mu?", "cevap": "Evet", "cevaplayan": "Patron", "zaman": "09.12.2026 15:00"}, {"soru": "Masrafı kim öder?", "cevap": ""}],
                             "sonuc": "bekliyor", "sonuc_etiket": "Bekliyor"}],
                "isler": [{"dosya": 7, "baslik": "Banka cevabı", "zaman": "09.12.2026 10:00", "durum": "tamamlandi", "durum_etiket": "Tamamlandı", "sonuc_etiketi": "Olumsuz", "not": "Hesapta para yok"}],
                "uyap_isleri": [{"zaman": "09.12.2026 13:00", "ad": "Tebligatlar", "kapsam": "İzmir 1. İcra Dairesi", "dosya_sayisi": 40, "durum_etiket": "Bitti", "mesaj": "Tamamlandı."}],
                "elle": [{"zaman": "09.12.2026 16:00", "dosya": null, "metin": "Adliyede dosya incelendi."}],
                "ertelemeler": []}],
            "eksik": [{"dosya": 7, "evrak": 3, "ne": "tensip"}],
        });
        let hepsi = bolum_secimi(None);
        let model = pdf_modeli(&v, BAGLANTI_KOKU, &hepsi);
        // Elle bakmak için: `CU_RAPOR_PDF=cikti.pdf cargo test --lib rapordan_pdf` örnek raporu yazar.
        if let Ok(yol) = std::env::var("CU_RAPOR_PDF") {
            std::fs::write(yol, crate::dosya_pdf::uret(&model).unwrap()).unwrap();
        }
        let metin = model.to_string();
        assert!(metin.contains("Günlük İş Raporu · 09.12.2026") && metin.contains("Ayşe Personel") && metin.contains("Hesapta para yok"), "{metin}");
        assert!(metin.contains("https://www.cokluuyap.com/#cu-dosya=7") && metin.contains("Borçlu: ÖRNEK BORÇLU") && metin.contains("Alacaklı: ÖRNEK BANKA A.Ş."));
        assert!(metin.contains("1 talebin ya da kararın metni"));
        for parca in ["Açılan takipler", "2026/10552", "1.407,75 TL", "Görüşmeler", "Ödeme sözü: 31.12.2026 5.000,00 TL", "Onaya sunulanlar",
                      "Belge: Haciz ihbarnamesi", "Onaylandı\\nPatron", "Programdaki UYAP işleri", "İzmir 1. İcra Dairesi · 40 dosya",
                      "Elle yazılan iş kayıtları", "Adliyede dosya incelendi.", "Talebin reddine karar verildi.",
                      "Soru: Haciz için onay\\nYanıtla / incele", "https://www.cokluuyap.com/#cu-is=55", "1. Haciz konsun mu?\\nYanıt: Evet (Patron, 09.12.2026 15:00)",
                      "2. Masrafı kim öder?\\nYanıt: (bekliyor)"] {
            assert!(metin.contains(parca), "{parca} yok: {metin}");
        }
        assert!(!metin.contains("düzenlendi"), "düzenlenmemiş raporda not yok");
        // Satır çıkarılınca özet yeniden sayılır.
        let mut y = v.clone();
        y["kisiler"][0]["onaylar"].as_array_mut().unwrap().pop();
        ozet_yeniden(&mut y);
        assert_eq!((&y["ozet"]["onaya"], &y["ozet"]["onaylanan"], &y["ozet"]["onay_bekleyen"]), (&json!(1), &json!(1), &json!(0)));
        assert_eq!((&y["ozet"]["sonuclanan"], &y["ozet"]["ret"], &y["ozet"]["tamamlanan"], &y["ozet"]["olumsuz"]), (&json!(1), &json!(1), &json!(1), &json!(0)));
        assert_eq!((&y["ozet"]["takip"], &y["ozet"]["gorusme"], &y["ozet"]["uyap_is"], &y["ozet"]["elle_kayit"]), (&json!(1), &json!(1), &json!(1), &json!(1)));
        assert_eq!(y["kisiler"][0]["ozet"]["onaya"], 1);
        let mut d = v.clone();
        d["duzenleme"] = json!({"cikan": 2, "degisen": 1});
        assert!(pdf_modeli(&d, BAGLANTI_KOKU, &hepsi).to_string().contains("Bu rapor hazırlayan tarafından düzenlendi: 2 satır çıkarıldı, 1 metin değiştirildi."));
        let (xml, _) = crate::dosya_pdf::udf_icerigi(&model).unwrap();
        assert!(xml.contains("link=\"https://www.cokluuyap.com/#cu-dosya=7\""), "UDF'de bağlantı niteliği");
        let p = pdf(&v, BAGLANTI_KOKU, &hepsi).unwrap();
        if let Ok(yol) = std::env::var("CU_RAPOR_PDF") {
            std::fs::write(yol, &p).unwrap();
        }
        let s = String::from_utf8_lossy(&p);
        assert!(s.starts_with("%PDF") && s.contains("/Subtype /Link") && s.contains("/URI (https://www.cokluuyap.com/#cu-dosya=7)"), "PDF'te tıklanır bağlantı");
        assert!(!pdf_modeli(&v, "javascript:x", &hepsi).to_string().contains("cu-dosya"), "geçersiz kökle bağlantı yok");
        // Bölüm seçimi: yalnız talepler, metinsiz; özet, görüşme ve öteki bölümler yazılmaz.
        let az = pdf_modeli(&v, BAGLANTI_KOKU, &bolum_secimi(Some("talep, bilinmeyen"))).to_string();
        assert!(az.contains("Talepler") && az.contains("Ret"), "{az}");
        for yok in ["Talebin reddine karar verildi.", "Görüşmeler", "Açılan takipler", "Hesapta para yok", "kartlar", "metni UYAP'tan alınmadığı"] {
            assert!(!az.contains(yok), "{yok} yazılmamalı: {az}");
        }
        assert_eq!(bolum_secimi(Some("")).len(), BOLUMLER.len(), "seçim yoksa hepsi");
        assert_eq!(bolum_secimi(Some("xyz")).len(), BOLUMLER.len(), "tanınmayan seçim hepsi sayılır");
    }

    #[test]
    fn kucuk_yardimcilar() {
        assert_eq!(daire_anahtari("Izmir 10. Icra Dairesi"), daire_anahtari("İzmir 10. İcra Dairesi"));
        assert_ne!(daire_anahtari("İzmir 10. İcra Dairesi"), daire_anahtari("İzmir 11. İcra Dairesi"));
        assert_eq!(tl(1407.75), "1.407,75 TL");
        assert_eq!(tl(1_234_567.5), "1.234.567,50 TL");
        assert_eq!(tl(12.0), "12,00 TL");
        assert_eq!(zaman_sirasi("09.12.2026 10:05"), "20261209 10:05");
        assert_eq!(onay_sonucu(None, false).0, "bekliyor");
        assert_eq!(onay_sonucu(Some("tamamlandi"), false).0, "onaylandi");
        assert_eq!(onay_sonucu(Some("acik"), false).0, "geri");
        assert_eq!(onay_sonucu(Some("devam"), true).0, "geri_cekildi");
        let mut o = Ozet { takip: 2, gonderilen: 1, ..Default::default() };
        o.ekle(&Ozet::jsondan(&json!({"takip": 3, "elle_kayit": 4})));
        assert_eq!((o.takip, o.gonderilen, o.elle_kayit), (5, 1, 4));
        assert_eq!(Ozet::jsondan(&o.json()), o, "JSON'a gidip gelir");
    }

    /// Elle: kaydedilmiş rapor JSON'undan (uç yanıtı ya da `veri`) PDF; bütün bölümler.
    /// `CU_RAPOR_JSON=rapor.json CU_RAPOR_PDF=cikti.pdf cargo test --lib ornek_rapor_jsondan_pdf -- --ignored`
    #[test]
    #[ignore]
    fn ornek_rapor_jsondan_pdf() {
        let (Ok(g), Ok(c)) = (std::env::var("CU_RAPOR_JSON"), std::env::var("CU_RAPOR_PDF")) else { return };
        let j: Value = serde_json::from_str(&std::fs::read_to_string(g).unwrap()).unwrap();
        let v = if j["veri"].is_object() { j["veri"].clone() } else { j };
        std::fs::write(c, pdf(&v, BAGLANTI_KOKU, &bolum_secimi(None)).unwrap()).unwrap();
    }

    /// Elle: kaydedilmiş rapor JSON'undan sade PDF (15.12.2026).
    /// `CU_RAPOR_JSON=rapor.json CU_RAPOR_PDF=cikti.pdf cargo test --lib ornek_sade_pdf -- --ignored`
    #[test]
    #[ignore]
    fn ornek_sade_pdf() {
        let (Ok(g), Ok(c)) = (std::env::var("CU_RAPOR_JSON"), std::env::var("CU_RAPOR_PDF")) else { return };
        let j: Value = serde_json::from_str(&std::fs::read_to_string(g).unwrap()).unwrap();
        let v = if j["veri"].is_object() { j["veri"].clone() } else { j };
        std::fs::write(c, sade_pdf(&v, BAGLANTI_KOKU).unwrap()).unwrap();
    }

    /// Eski arşivlerde onaya gönderilen işler `isler`in içindeydi: PDF onları "Onaya sunulanlar"da gösterir.
    #[test]
    fn eski_arsiv_pdf() {
        let v = json!({"bas": "2026-12-09", "son": "2026-12-09", "bas_metin": "09.12.2026", "ozet": {}, "dosyalar": {},
            "kisiler": [{"hesap": "a@b", "ad": "A", "ozet": {},
                "isler": [{"baslik": "Dilekçe", "durum": "onayda", "durum_etiket": "Onaya gönderildi", "zaman": "09.12.2026 10:00"},
                          {"baslik": "Eski iptal", "durum": "iptal", "durum_etiket": "İptal edildi", "zaman": "09.12.2026 11:00"}],
                "talepler": [], "ertelemeler": []}]});
        let m = pdf_modeli(&v, "", &bolum_secimi(None)).to_string();
        assert!(m.contains("Onaya sunulanlar") && m.contains("Dilekçe") && m.contains("İptal edilen işler") && m.contains("Eski iptal"), "{m}");
    }

    /// Sade rapor: görüşmeler dosyaya göre gruplanır; verilen işler arasındaki onay işi "Sorularım"da tekrar yazılmaz.
    #[test]
    fn sade_bolumler_gruplar() {
        let k = json!({"gorusmeler": [{"dosya": 5, "sekil_etiket": "Telefon", "gorusulen": "Ali", "metin": "Açmadı"},
                                      {"dosya": 5, "sekil_etiket": "Telefon", "metin": "Ödeyecek", "odeme": {"tarih": "20.12.2026", "tutar": 5000.0}},
                                      {"dosya": 7, "sekil_etiket": "WhatsApp"}],
                       "verilen_isler": [{"gorev": 11, "yapildi": "onayda"}],
                       "onaylar": [{"gorev": 11, "sonuc": "bekliyor"}, {"gorev": 12, "sonuc": "onaylandi"}]});
        let (a, v, s) = sade_bolumler(&k);
        assert_eq!((a.len(), a[0].1.len(), v.len(), s.len()), (2, 2, 1, 1));
        assert_eq!(s[0]["gorev"], 12);
        assert_eq!(gorusme_cumlesi(&a[0].1[1]), "Telefon: Ödeyecek. Ödeme sözü 20.12.2026, 5.000,00 TL");
        let bos = sade_pdf_modeli(&json!({"bas": "2026-12-15", "son": "2026-12-15", "bas_metin": "15.12.2026", "kisiler": []}), "").to_string();
        assert!(bos.contains("rapora girecek görüşme, verilen iş ya da soru yok"), "{bos}");
    }

    #[test]
    fn uye_yalniz_kendini_gorur() {
        let v = json!({"kisiler": [
            {"hesap": "a@b", "ozet": {"gonderilen": 2, "ret": 1}},
            {"hesap": "c@d", "ozet": {"gonderilen": 5}},
        ], "ozet": {"gonderilen": 7}});
        let s = suz(v.clone(), Some("a@b"));
        assert_eq!((s["kisiler"].as_array().unwrap().len(), &s["ozet"]["gonderilen"], &s["ozet"]["ret"]), (1, &json!(2), &json!(1)));
        assert_eq!(suz(v, None)["kisiler"].as_array().unwrap().len(), 2, "yönetici herkesi görür");
    }
}

/// Uçtan uca (gerçek PostgreSQL; `veritabani::tests::uctan_uca` çağırır): talepler, işler, ertelemeler, yetki, arşiv.
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    // Taleplerim satırları bugüne göre kurulur (öteki senaryoların kayıtları da bugünlüdür).
    let bugun = chrono::Local::now().date_naive();
    let gun = |n: i64| (bugun - chrono::Duration::days(n)).format("%Y-%m-%d").to_string();
    // Kişiler ve bir dosya (alacaklı vekiliyiz).
    c.batch_execute(
        "INSERT INTO kullanici (hesap_adi, ad, rol) VALUES ('rapor-uye@buro', 'Ayşe Personel', 'uye'), ('rapor-yon@buro', 'Patron', 'yonetici')
         ON CONFLICT DO NOTHING",
    )
    .unwrap();
    let uye: i64 = c.query_one("SELECT id FROM kullanici WHERE hesap_adi = 'rapor-uye@buro'", &[]).unwrap().get(0);
    let kunye = json!({"dosyaId": "gr-2026/951", "dosyaNo": "2026/951", "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35,
                       "dosyaTur": "İcra Dosyası", "birimAdi": "Rapor Denemesi İcra Dairesi", "birimId": 98751, "dosyaAcilisTarihi": "01.03.2026"});
    let (dosya, _) = crate::icra_veri::dosya_kunyesi_kaydet(c, &kunye, Some(crate::icra_veri::YargiTuru::Icra.kod())).unwrap();
    crate::icra_kayit::dosya_taraf_kaydet(
        c,
        dosya,
        &[json!({"adi": "RAPOR BANKASI A.Ş.", "rol": "Alacaklı", "kisiKurum": "Kurum"}), json!({"adi": "RAPOR BORÇLUSU", "rol": "Borçlu", "kisiKurum": "Kişi"})],
        &|_: &str| {},
    )
    .unwrap();
    c.execute("UPDATE dosya_taraf SET bizim_vekil = true WHERE dosya_id = $1 AND rol = 'alacakli'", &[&dosya]).unwrap();
    // Talep: programdan gönderilen haciz kaldırma talebi (evrak metni kayıtlı), evrak listesinde talep ve "Red" tensibi;
    // tensibin belgesi kayıtlı (karar metni). Ayrıca belgesi kayıtlı olmayan ikinci bir genel talep (eksik metin).
    c.execute(
        "INSERT INTO haciz_talebi_gonderim (dosya_id, kalem, konu, sonuc, yazan, evrak_metni, zaman)
         VALUES ($1, 'talep', 'Haciz Kaldırma Talebi', 'gonderildi', 'rapor-uye@buro', 'Borçlunun   araçları üzerindeki hacizlerin kaldırılmasını talep ederim.', $2::text::timestamptz)",
        &[&dosya, &format!("{} 08:30:00+03", gun(0))],
    )
    .unwrap();
    for (no, tur, aciklama, saat, ekler) in [
        (9501, "Avukat Portal Genel Talebi", "Haciz Kaldırma Talebi, ", "09:00", Value::Null),
        (9502, "Tensip Zaptı", "Karar/ Red", "15:00", json!([{"sira": 1, "ad": "Kararla İlişkili Tensip - Haciz Kaldırma Talebi"}])),
        (9503, "Avukat Portal Genel Talebi", "Dosyadaki Avansın İadesi, ", "11:00", Value::Null),
    ] {
        c.execute(
            "INSERT INTO evrak (dosya_id, birim_evrak_no, evrak_turu, aciklama, evrak_tarihi, ekler) VALUES ($1, $2, $3, $4, $5::text::timestamp, $6)",
            &[&dosya, &no, &tur, &aciklama, &format!("{} {saat}", gun(0)), &(!ekler.is_null()).then_some(ekler)],
        )
        .unwrap();
    }
    let udf = crate::udf_oku::deneme_udf(
        r#"<template><content><![CDATA[T.C. kararAciklama]]></content><elements><field fieldName="kararAciklama" startOffset="5" length="13"/></elements><data><kararAciklama>Dosyada kesinleşmiş haciz bulunduğundan talebin REDDİNE karar verildi.</kararAciklama></data></template>"#,
    );
    crate::evrak_belge::kaydet(c, dosya, 9502, &udf).unwrap();
    // İş: olumsuz tamamlandı (gerekçeli), biri ertelendi, özel iş tamamlandı.
    let gun0 = gun(0);
    let gorev = |c: &mut postgres::Client, baslik: &str, gizli: bool| -> i64 {
        c.query_one(
            "INSERT INTO gorev (baslik, son_tarih, sorumlu_id, olusturan_id, dosya_id, birim_adi, dosya_no, gizli) VALUES ($1, $5::text::date, $2, $2, $3, 'DENEME İCRA', '2026/951', $4) RETURNING id",
            &[&baslik, &uye, &dosya, &gizli, &gun0],
        )
        .unwrap()
        .get(0)
    };
    let g1 = gorev(c, "Banka cevabını kontrol et", false);
    let g2 = gorev(c, "Tebligat takibi", false);
    let g3 = gorev(c, "Kişisel not", true);
    let zaman = format!("{} 10:00:00+03", gun(0));
    for (g, a) in [(g1, json!({"eski": "acik", "yeni": "tamamlandi", "sonuc": "olumsuz", "not": "Borçlunun hesabında para yok"})),
                   (g3, json!({"eski": "acik", "yeni": "tamamlandi", "sonuc": "olumlu", "not": ""}))] {
        c.execute("INSERT INTO gorev_olay (gorev_id, kullanici_id, tur, ayrinti, olusturulma) VALUES ($1, $2, 'durum', $3, $4::text::timestamptz)", &[&g, &uye, &a, &zaman]).unwrap();
    }
    c.execute(
        "INSERT INTO gorev_erteleme (gorev_id, isteyen_id, eski_tarih, yeni_tarih, gerekce, durum, olusturulma) VALUES ($1, $2, $4::text::date, $4::text::date + 3, 'Müvekkilden bilgi bekleniyor', 'kabul', $3::text::timestamptz)",
        &[&g2, &uye, &zaman, &gun0],
    )
    .unwrap();
    // Başka gün olay: rapora girmez.
    c.execute("INSERT INTO gorev_olay (gorev_id, kullanici_id, tur, ayrinti, olusturulma) VALUES ($1, $2, 'durum', $3, $4::text::timestamptz)",
              &[&g2, &uye, &json!({"yeni": "tamamlandi", "sonuc": "olumlu"}), &format!("{} 10:00:00+03", gun(8))]).unwrap();

    // ── Yeni bölümler (12.12.2026) ──
    let yon: i64 = c.query_one("SELECT id FROM kullanici WHERE hesap_adi = 'rapor-yon@buro'", &[]).unwrap().get(0);
    let saat = |s: &str| format!("{} {s}:00+03", gun(0));
    // Onaya sunulan iş: yönetici onayladı; ikinci iş onay bekliyor; onay isteyen erteleme bekliyor.
    let g4 = gorev(c, "Dilekçe taslağı", false);
    let g5 = gorev(c, "Haciz müzekkeresi", false);
    // Soran kendi geri çektiği iş rapora hiç girmez (15.12.2026).
    let g7 = gorev(c, "Geri çekilen soru", false);
    for (g, kim, a, z) in [
        (g4, uye, json!({"eski": "acik", "yeni": "onayda", "not": "Kontrol eder misiniz?"}), saat("11:00")),
        (g4, yon, json!({"eski": "onayda", "yeni": "tamamlandi", "sonuc": "olumlu", "not": "Uygun"}), saat("11:30")),
        (g5, uye, json!({"eski": "acik", "yeni": "onayda", "not": ""}), saat("12:00")),
        (g7, uye, json!({"eski": "acik", "yeni": "onayda", "not": "Yanlış soru"}), saat("12:05")),
        (g7, uye, json!({"eski": "onayda", "yeni": "acik", "not": ""}), saat("12:10")),
    ] {
        c.execute("INSERT INTO gorev_olay (gorev_id, kullanici_id, tur, ayrinti, olusturulma) VALUES ($1, $2, 'durum', $3, $4::text::timestamptz)", &[&g, &kim, &a, &z]).unwrap();
    }
    let g6 = gorev(c, "Bilirkişi raporu", false);
    c.execute(
        "INSERT INTO gorev_erteleme (gorev_id, isteyen_id, eski_tarih, yeni_tarih, gerekce, durum, olusturulma) VALUES ($1, $2, $4::text::date, $4::text::date + 5, 'Rapor gelmedi', 'bekliyor', $3::text::timestamptz)",
        &[&g6, &uye, &saat("13:00"), &gun0],
    )
    .unwrap();
    // Görüşme: görüşmeyi yönetici yaptı, notu üye yazdı → yöneticinin raporunda. İkincisi büro dışı → yazanın (üyenin).
    for (gorusen, metin) in [(Some(yon), "Müvekkil arandı"), (None, "Borçlu vekili aradı")] {
        c.execute(
            "INSERT INTO iletisim_notu (dosya_id, zaman, sekil, gorusulen, gorusen_id, gorusen_ad, metin, yazan_id, yazan_ad, telefon)
             VALUES ($1, $2::text::timestamptz, 'telefon', 'Müvekkil', $3, '', $4, $5, 'Ayşe Personel', '05321234567')",
            &[&dosya, &saat("14:00"), &gorusen, &metin, &uye],
        )
        .unwrap();
    }
    // Açılan takip (daire adı UYAP iletisindeki gibi "Icra" yazımıyla) ve büroda olmayan ikinci takip.
    assert!(crate::yeni_takip::takip_acilis_yaz(c, "rapor-uye@buro", "Rapor Denemesi Icra Dairesi", "2026/951", "RAPOR BANKASI / RAPOR BORÇLUSU", Some(1407.75)).unwrap());
    assert!(!crate::yeni_takip::takip_acilis_yaz(c, "rapor-uye@buro", "Rapor Denemesi Icra Dairesi", "2026/951", "", None).unwrap(), "aynı takip ikinci kez yazılmaz");
    crate::yeni_takip::takip_acilis_yaz(c, "rapor-uye@buro", "Başka İcra Dairesi", "2026/77", "X / Y", None).unwrap();
    // UYAP açılış tarihi bugün olan iki büro dosyası: yakalanan takibinki çift sayılmaz, öteki "Kimin yaptığı bilinmiyor"a.
    c.execute("UPDATE dosya SET acilis_tarihi = now() WHERE id = $1", &[&dosya]).unwrap();
    let kunye2 = json!({"dosyaId": "gr-2026/952", "dosyaNo": "2026/952", "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35,
                        "dosyaTur": "İcra Dosyası", "birimAdi": "Rapor Denemesi İcra Dairesi", "birimId": 98751, "dosyaAcilisTarihi": gun_metni(bugun)});
    let (dosya2, _) = crate::icra_veri::dosya_kunyesi_kaydet(c, &kunye2, Some(crate::icra_veri::YargiTuru::Icra.kod())).unwrap();
    // UYAP işleri: üyenin tek dosya işi ve toplu işi; kendiliğinden çalışan iş (hesapsız) girmez.
    let u1 = crate::icra_degisiklik::kayit_ac_kim(c, "dosya", "Tek dosya", "rapor-uye@buro", Some(dosya)).unwrap();
    crate::icra_degisiklik::kayit_dosya_sayisi(c, u1, 1).unwrap();
    crate::icra_degisiklik::kayit_kapat(c, u1, "bitti", "Tamamlandı.", &[]).unwrap();
    let u2 = crate::icra_degisiklik::kayit_ac_kim(c, "tebligat", "Seçilen 12 dosya", "rapor-uye@buro", None).unwrap();
    crate::icra_degisiklik::kayit_dosya_sayisi(c, u2, 12).unwrap();
    crate::icra_degisiklik::kayit_ac(c, "liste", "Bütün açık dosyalar").unwrap();
    // Elle iş kaydı: üye ekler; başkası silemez, kendisi siler; ileri gün ve boş metin olmaz.
    let e1 = elle_ekle(c, "rapor-uye@buro", &json!({"gun": gun(0), "saat": "16:30", "dosya": dosya, "metin": "Adliyede dosya incelendi"}), bugun).unwrap()["id"].as_i64().unwrap();
    let e2 = elle_ekle(c, "rapor-uye@buro", &json!({"metin": "Silinecek kayıt"}), bugun).unwrap()["id"].as_i64().unwrap();
    assert!(elle_ekle(c, "rapor-uye@buro", &json!({"gun": (bugun + chrono::Duration::days(1)).to_string(), "metin": "x"}), bugun).is_err());
    assert!(elle_ekle(c, "rapor-uye@buro", &json!({"metin": "  "}), bugun).is_err());
    assert!(elle_ekle(c, "rapor-uye@buro", &json!({"gun": gun(30), "metin": "x"}), bugun).is_err(), "7 günden eski");
    assert!(elle_sil(c, "rapor-yon@buro", e2).is_err(), "başkasının kaydı silinmez");
    elle_sil(c, "rapor-uye@buro", e2).unwrap();

    let k = |personel: Option<&str>, bakan: Option<&str>| Kapsam { bas: bugun, son: bugun, personel: personel.map(str::to_string), bakan: bakan.map(str::to_string) };
    // Üyenin kendi raporu: özel işi de görür.
    let v = rapor(c, &k(Some("rapor-uye@buro"), Some("rapor-uye@buro")), bugun).unwrap();
    let ki = &v["kisiler"][0];
    assert_eq!((ki["ad"].as_str(), ki["isler"].as_array().unwrap().len(), ki["ertelemeler"].as_array().unwrap().len()), (Some("Ayşe Personel"), 2, 1), "{v}");
    // Onaylar: iki iş (biri onaylandı, biri bekliyor) ve onay bekleyen erteleme; erteleme "Ertelenen işler"e girmez.
    let onay = ki["onaylar"].as_array().unwrap();
    assert_eq!(onay.len(), 3, "{}", ki["onaylar"]);
    assert!(onay.iter().all(|o| o["gorev"] != g7), "geri çekilen iş raporda: {}", ki["onaylar"]);
    let o4 = onay.iter().find(|o| o["gorev"] == g4).unwrap();
    assert_eq!((&o4["sonuc"], &o4["karar_veren"], &o4["karar_notu"], &o4["not"]), (&json!("onaylandi"), &json!("Patron"), &json!("Uygun"), &json!("Kontrol eder misiniz?")));
    assert_eq!(onay.iter().find(|o| o["gorev"] == g5).unwrap()["sonuc"], "bekliyor");
    let oe = onay.iter().find(|o| o["gorev"] == g6).unwrap();
    assert_eq!((&oe["tur"], &oe["sonuc"]), (&json!("erteleme"), &json!("bekliyor")));
    assert_eq!((&v["ozet"]["onaya"], &v["ozet"]["onaylanan"], &v["ozet"]["onay_bekleyen"]), (&json!(3), &json!(1), &json!(2)));
    // Görüşme: büro dışı görüşme yazanın raporunda; yöneticinin yaptığı onun raporunda.
    let gor = ki["gorusmeler"].as_array().unwrap();
    assert_eq!((gor.len(), &gor[0]["metin"], &gor[0]["sekil_etiket"]), (1, &json!("Borçlu vekili aradı"), &json!("Telefon")), "{}", ki["gorusmeler"]);
    assert_eq!(gor[0]["telefon"], "0532 123 45 67");
    // Açılan takipler: büroda olan dosyaya bağlanır ("Icra" / "İcra" farkına rağmen); öteki bağsız.
    let tk = ki["takipler"].as_array().unwrap();
    assert_eq!(tk.len(), 2, "{}", ki["takipler"]);
    assert_eq!((&tk[0]["dosya"], &tk[0]["harc"]), (&json!(dosya), &json!(1407.75)));
    assert!(tk[1]["dosya"].is_null());
    // UYAP işleri: hesapsız iş girmez.
    let ui = ki["uyap_isleri"].as_array().unwrap();
    assert_eq!(ui.len(), 2, "{}", ki["uyap_isleri"]);
    assert_eq!((&ui[0]["ad"], &ui[0]["dosya"], &ui[1]["dosya_sayisi"], &ui[1]["durum_etiket"]), (&json!("Tek dosya: UYAP'tan alma"), &json!(dosya), &json!(12), &json!("Sürüyor")));
    // Elle kayıt: silinen girmez.
    let el = ki["elle"].as_array().unwrap();
    assert_eq!((el.len(), el[0]["id"].as_i64(), &el[0]["zaman"]), (1, Some(e1), &json!(format!("{} 16:30", gun_metni(bugun)))));
    // Taraflar: dosyanın alacaklısı ve borçlusu.
    assert_eq!(v["dosyalar"][dosya.to_string()]["alacakli"], "RAPOR BANKASI A.Ş.");
    // Yöneticinin raporunda kendi görüşmesi ve onayladığı iş ("Onaylayarak tamamladı").
    let yv = rapor(c, &k(Some("rapor-yon@buro"), Some("rapor-yon@buro")), bugun).unwrap();
    let yk = &yv["kisiler"][0];
    assert_eq!(yk["gorusmeler"][0]["metin"], "Müvekkil arandı", "{yv}");
    assert_eq!(yk["isler"].as_array().unwrap().iter().find(|i| i["gorev"] == g4).unwrap()["durum_etiket"], "Onaylayarak tamamladı");
    assert!(yk["takipler"].as_array().unwrap().is_empty() && yk["elle"].as_array().unwrap().is_empty());
    // PDF (gerçek rapordan, bütün bölümler) üretilir.
    let p = pdf(&v, BAGLANTI_KOKU, &bolum_secimi(None)).unwrap();
    assert!(p.starts_with(b"%PDF"));
    let is1 = ki["isler"].as_array().unwrap().iter().find(|i| i["gorev"] == g1).unwrap();
    assert_eq!((&is1["sonuc_etiketi"], &is1["not"], &is1["durum_etiket"]), (&json!("Olumsuz"), &json!("Borçlunun hesabında para yok"), &json!("Tamamlandı")));
    assert_eq!((&ki["ertelemeler"][0]["gerekce"], &ki["ertelemeler"][0]["yeni"], &ki["ertelemeler"][0]["durum_etiket"]),
               (&json!("Müvekkilden bilgi bekleniyor"), &json!(gun_metni(bugun + chrono::Duration::days(3))), &json!("Ertelendi")));
    assert_eq!((&v["ozet"]["olumsuz"], &v["ozet"]["olumlu"], &v["ozet"]["ertelenen"]), (&json!(1), &json!(1), &json!(1)));
    assert!(v["dosyalar"][dosya.to_string()]["uyap"]["dosyaNo"].is_string(), "UYAP'ta aç için kart");
    assert_eq!(v["dosyalar"][dosya.to_string()]["borclu"], "RAPOR BORÇLUSU");
    // Talep: gönderen bu kişi; aynı gün gönderildi ve reddedildi. İçerik gönderim kaydından, karar metni tensip belgesinden.
    let t = ki["talepler"].as_array().unwrap();
    assert_eq!(t.len(), 1, "{v}");
    assert_eq!((&t[0]["gonderildi"], &t[0]["sonuclandi"], &t[0]["sonuc"]["kod"], &t[0]["sonuc"]["etiket"]), (&json!(true), &json!(true), &json!("ret"), &json!("Ret")));
    assert_eq!((&t[0]["metin"], &t[0]["metin_kaynagi"]), (&json!("Borçlunun araçları üzerindeki hacizlerin kaldırılmasını talep ederim."), &json!("program")));
    assert_eq!(t[0]["sonuc"]["metin"], "Dosyada kesinleşmiş haciz bulunduğundan talebin REDDİNE karar verildi.");
    assert_eq!((&v["ozet"]["gonderilen"], &v["ozet"]["ret"]), (&json!(1), &json!(1)));
    // Herkesin raporu: gönderen bilinmeyen avans iadesi talebi ayrı başlıkta; talep belgesi kayıtlı değil → eksik.
    let h = rapor(c, &k(None, Some("rapor-yon@buro")), bugun).unwrap();
    let bilinmeyen = h["kisiler"].as_array().unwrap().iter().find(|x| x["hesap"] == "").expect("gönderen bilinmiyor başlığı");
    assert_eq!(bilinmeyen["ad"], BILINMEYEN);
    assert!(bilinmeyen["talepler"].as_array().unwrap().iter().any(|x| x["konu"].as_str().unwrap_or("").starts_with("Dosyadaki Avans")));
    let bt = bilinmeyen["takipler"].as_array().unwrap();
    assert!(bt.iter().any(|x| x["dosya"] == json!(dosya2) && x["dosya_no"] == "2026/952" && x["harc"].is_null() && x["kaynak"] == "uyap_acilis"), "{}", bilinmeyen["takipler"]);
    assert!(!bt.iter().any(|x| x["dosya"] == json!(dosya)), "yakalanan takip çift sayılmaz");
    assert!(v["kisiler"].as_array().unwrap().iter().all(|x| x["hesap"] != ""), "kişi raporunda bilinmeyen başlık yok");
    assert!(h["eksik"].as_array().unwrap().iter().any(|x| x["evrak"] == 9503 && x["ne"] == "talep"), "{}", h["eksik"]);
    assert!(!h["eksik"].as_array().unwrap().iter().any(|x| x["evrak"] == 9502), "tensip belgesi kayıtlı");
    // Yönetici başkasının raporuna bakarken özel iş görünmez.
    let y = rapor(c, &k(Some("rapor-uye@buro"), Some("rapor-yon@buro")), bugun).unwrap();
    assert_eq!(y["kisiler"][0]["isler"].as_array().unwrap().len(), 1, "özel iş yalnız sahibine");
    // Arşiv: özel iş girmez; üye arşivde yalnız kendini görür.
    arsivle(c, bugun, bugun).unwrap();
    let a = arsiv_oku(c, bugun, None).unwrap().unwrap();
    assert!(a["kisiler"].as_array().unwrap().iter().all(|x| x["isler"].as_array().unwrap().iter().all(|i| i["gorev"] != g3)));
    let au = arsiv_oku(c, bugun, Some("rapor-yok@buro")).unwrap().unwrap();
    assert!(au["kisiler"].as_array().unwrap().is_empty());
    let l = arsiv_listesi(c, None).unwrap();
    assert_eq!(l["gunler"][0]["gun"], json!(bugun.to_string()));
    // Eksik arşiv günleri: saat geçmeden bugün yok; dünkü (arşivi olmayan) gün var.
    let once = bugun.and_hms_opt(9, 0, 0).unwrap();
    let gunler = arsivlenecek_gunler(c, once).unwrap();
    assert!(!gunler.contains(&bugun) && gunler.contains(&(bugun - chrono::Duration::days(1))));
    assert_eq!(arsiv_saati_yaz(c, "19:05").unwrap()["arsiv_saati"], "19:05");
    assert!(arsiv_saati_yaz(c, "25:00").is_err());

    // ── Sade rapor (15.12.2026): verilen işler ve alacaklı / borçlu ──
    let ku = crate::is_veri::Kisi { id: uye, yonetici: false };
    let ky = crate::is_veri::Kisi { id: yon, yonetici: true };
    // Üyenin elle yazdığı, patronun sözlü verdiği iş (açık, dosyalı).
    let v1 = crate::is_veri::gorev_ac(c, Some(&ku), &crate::is_veri::YeniGorev { baslik: "Borçluyu ara".into(), son_tarih: Some(bugun),
        dosya_id: Some(dosya), talep_eden_id: Some(yon), ..Default::default() }, bugun).unwrap();
    // Patronun İş Listesi'nden verdiği iş: tamamlandı.
    let v2 = crate::is_veri::gorev_ac(c, Some(&ky), &crate::is_veri::YeniGorev { baslik: "Müvekkile rapor yaz".into(), son_tarih: Some(bugun),
        sorumlu_id: Some(uye), ..Default::default() }, bugun).unwrap();
    crate::is_veri::durum_degistir(c, &ku, v2, "tamamlandi", "olumlu", "Yazıldı, gönderildi", bugun).unwrap();
    // Dünden kalan, günü geçmiş verilen iş: bugün de "Yapılmadı" görünür.
    let v3 = crate::is_veri::gorev_ac(c, Some(&ky), &crate::is_veri::YeniGorev { baslik: "Dosyayı incele".into(),
        son_tarih: Some(bugun - chrono::Duration::days(1)), sorumlu_id: Some(uye), ..Default::default() }, bugun).unwrap();
    c.execute("UPDATE gorev SET olusturulma = now() - interval '1 day' WHERE id = $1", &[&v3]).unwrap();
    // Üyenin kendi işi verilen iş değildir.
    let v4 = crate::is_veri::gorev_ac(c, Some(&ku), &crate::is_veri::YeniGorev { baslik: "Kendi işim".into(), son_tarih: Some(bugun), ..Default::default() }, bugun).unwrap();
    let v = rapor(c, &k(Some("rapor-uye@buro"), Some("rapor-uye@buro")), bugun).unwrap();
    let vi = v["kisiler"][0]["verilen_isler"].as_array().unwrap().clone();
    let bul = |g: i64| vi.iter().find(|x| x["gorev"] == g).cloned();
    assert!(bul(v4).is_none(), "kendi işi verilen iş değil: {vi:?}");
    let (b1, b2, b3) = (bul(v1).unwrap(), bul(v2).unwrap(), bul(v3).unwrap());
    assert_eq!((&b1["yapildi"], &b1["isteyen"], &b1["elle"]), (&json!("hayir"), &json!("Patron"), &json!(true)));
    assert_eq!((&b2["yapildi"], &b2["not"], &b2["elle"]), (&json!("evet"), &json!("Yazıldı, gönderildi"), &json!(false)));
    assert_eq!((&b3["yapildi"], &b3["gecikme_gun"]), (&json!("hayir"), &json!(1)));
    // Dosya bilgisi alacaklı / borçlu; İş Listesi de aynı adları yazar.
    assert_eq!(v["dosyalar"][dosya.to_string()]["alacakli"], "RAPOR BANKASI A.Ş.");
    let g1j = crate::is_veri::gorev_ayrinti(c, &ku, v1, bugun).unwrap().unwrap();
    assert_eq!((&g1j["alacakli"], &g1j["borclu"], &g1j["talep_eden_adi"]), (&json!("RAPOR BANKASI A.Ş."), &json!("RAPOR BORÇLUSU"), &json!("Patron")));
    // Sade PDF: üç bölüm, taraf adları ve sayılar.
    let m = sade_pdf_modeli(&v, BAGLANTI_KOKU).to_string();
    assert!(m.contains("1) Aranan dosyalar") && m.contains("2) Verilen işler: 1 yapıldı, 2 yapılmadı") && m.contains("3) Sorularım"), "{m}");
    assert!(m.contains("Alacaklı: RAPOR BANKASI A.Ş.") && m.contains("Borçlu: RAPOR BORÇLUSU") && m.contains("Borçluyu ara"), "{m}");
    sade_pdf(&v, BAGLANTI_KOKU).unwrap();
    // Yarın kapanan iş, bugünün raporunda açıktı (geçmiş gün raporu o günkü hâli gösterir).
    let dun = Kapsam { bas: bugun - chrono::Duration::days(1), son: bugun - chrono::Duration::days(1), personel: Some("rapor-uye@buro".into()), bakan: None };
    let vd = rapor(c, &dun, bugun).unwrap();
    let dl = vd["kisiler"].as_array().unwrap().iter().flat_map(|x| x["verilen_isler"].as_array().cloned().unwrap_or_default()).collect::<Vec<_>>();
    assert!(dl.iter().any(|x| x["gorev"] == v3 && x["yapildi"] == "hayir") && !dl.iter().any(|x| x["gorev"] == v1), "{dl:?}");
    // Verildiği gün (15.12.2026): dün verilmiş ve dün yapılmış iş bugün girilir; dünün raporunda "Yapıldı", bugününkünde yok.
    let dun_gun = bugun - chrono::Duration::days(1);
    assert!(crate::is_veri::verilis_gunu_coz(&json!({"verilis_gunu": (bugun + chrono::Duration::days(1)).to_string()}), bugun).is_err(), "ileri gün");
    assert!(crate::is_veri::verilis_gunu_coz(&json!({"verilis_gunu": (bugun - chrono::Duration::days(8)).to_string()}), bugun).is_err(), "8 gün geri");
    assert_eq!(crate::is_veri::verilis_gunu_coz(&json!({}), bugun).unwrap(), None);
    let gun = crate::is_veri::verilis_gunu_coz(&json!({"verilis_gunu": dun_gun.to_string()}), bugun).unwrap().unwrap();
    let v5 = crate::is_veri::gorev_ac(c, Some(&ku), &crate::is_veri::YeniGorev { baslik: "Arabulucu ile görüşüldü".into(), son_tarih: Some(dun_gun),
        talep_eden_id: Some(yon), ..Default::default() }, bugun).unwrap();
    crate::is_veri::verilis_gunu_uygula(c, &ku, v5, gun, true, "Dönüş bekleniyor", bugun).unwrap();
    let vd = rapor(c, &dun, bugun).unwrap();
    let b5 = vd["kisiler"].as_array().unwrap().iter().flat_map(|x| x["verilen_isler"].as_array().cloned().unwrap_or_default()).find(|x| x["gorev"] == v5).unwrap();
    assert_eq!((&b5["yapildi"], &b5["not"]), (&json!("evet"), &json!("Dönüş bekleniyor")), "{b5}");
    let vb = rapor(c, &k(Some("rapor-uye@buro"), Some("rapor-uye@buro")), bugun).unwrap();
    assert!(!vb["kisiler"][0]["verilen_isler"].as_array().unwrap().iter().any(|x| x["gorev"] == v5), "dün kapanan iş bugün yok");
}
