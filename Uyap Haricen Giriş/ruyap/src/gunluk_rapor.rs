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
/// Gönderen bilinmeyen taleplerin başlığı (kişi anahtarı boş).
pub const BILINMEYEN: &str = "Gönderen bilinmiyor";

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
    talepler: Vec<RaporTalebi>,
    isler: Vec<Value>,
    ertelemeler: Vec<Value>,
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

    // ── İş Listesi: tamamlanan / onaya gönderilen / iptal edilen işler ──
    let gizli_kosulu = "(NOT g.gizli OR (k.hesap_adi IS NOT NULL AND k.hesap_adi = $3))";
    let bakan = k.bakan.clone().unwrap_or_default();
    for r in c
        .query(
            &format!(
                "SELECT (o.olusturulma AT TIME ZONE 'Europe/Istanbul'), coalesce(k.hesap_adi, ''), o.ayrinti, g.id, g.baslik, g.dosya_id,
                        g.birim_adi, g.dosya_no, g.taraf_adi, g.sonuc, g.sonuc_notu
                   FROM gorev_olay o JOIN gorev g ON g.id = o.gorev_id LEFT JOIN kullanici k ON k.id = o.kullanici_id
                  WHERE o.tur = 'durum' AND o.ayrinti->>'yeni' IN ('tamamlandi', 'onayda', 'iptal')
                    AND (o.olusturulma AT TIME ZONE 'Europe/Istanbul')::date BETWEEN $1 AND $2 AND {gizli_kosulu}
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
        kisiler.entry(hesap).or_default().isler.push(json!({
            "gorev": r.get::<_, i64>(3), "baslik": r.get::<_, String>(4), "dosya": dosya, "birim": r.get::<_, String>(6),
            "dosya_no": r.get::<_, String>(7), "taraf": r.get::<_, String>(8), "zaman": zaman.format("%d.%m.%Y %H:%M").to_string(),
            "durum": yeni, "durum_etiket": durum_etiketi(&yeni), "sonuc": sonuc, "sonuc_etiketi": sonuc_etiketi_is(&sonuc), "not": notu,
        }));
    }
    // ── İş Listesi: ertelemeler ──
    for r in c
        .query(
            &format!(
                "SELECT (e.olusturulma AT TIME ZONE 'Europe/Istanbul'), coalesce(k.hesap_adi, ''), e.eski_tarih, e.yeni_tarih, e.gerekce, e.durum,
                        e.karar_notu, coalesce(kv.ad, ''), g.id, g.baslik, g.dosya_id, g.birim_adi, g.dosya_no, g.taraf_adi
                   FROM gorev_erteleme e JOIN gorev g ON g.id = e.gorev_id LEFT JOIN kullanici k ON k.id = e.isteyen_id
                   LEFT JOIN kullanici kv ON kv.id = e.karar_veren_id
                  WHERE (e.olusturulma AT TIME ZONE 'Europe/Istanbul')::date BETWEEN $1 AND $2 AND {gizli_kosulu}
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
        kisiler.entry(hesap).or_default().ertelemeler.push(json!({
            "gorev": r.get::<_, i64>(8), "baslik": r.get::<_, String>(9), "dosya": dosya, "birim": r.get::<_, String>(11),
            "dosya_no": r.get::<_, String>(12), "taraf": r.get::<_, String>(13), "zaman": zaman.format("%d.%m.%Y %H:%M").to_string(),
            "eski": gun_metni(r.get(2)), "yeni": gun_metni(r.get(3)), "gerekce": r.get::<_, String>(4).trim(),
            "durum": durum, "durum_etiket": match durum.as_str() { "kabul" => "Ertelendi", "ret" => "Erteleme reddedildi", _ => "Onay bekliyor" },
            "karar_notu": r.get::<_, String>(6).trim(), "karar_veren": r.get::<_, String>(7),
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
                                       WHERE dt.dosya_id = d.id AND dt.rol = 'borclu' AND dt.uyapta_gorulmedi IS NULL), '')
                       FROM dosya d JOIN birim b ON b.id = d.birim_id WHERE d.id = ANY($1)"
                ),
                &[&idler],
            )
            .map_err(hata)?
        {
            let (birim, no): (String, String) = (r.get(1), r.get(2));
            dosya_bilgi.insert(
                r.get::<_, i64>(0).to_string(),
                json!({"birim": birim, "dosya_no": no, "borclu": r.get::<_, String>(9),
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
            "talepler": kr.talepler.iter().map(RaporTalebi::json).collect::<Vec<_>>(),
            "isler": kr.isler, "ertelemeler": kr.ertelemeler,
        }));
    }
    Ok(json!({
        "bas": k.bas.to_string(), "son": k.son.to_string(), "bas_metin": gun_metni(k.bas), "son_metin": gun_metni(k.son),
        "personel": k.personel, "personel_ad": k.personel.as_deref().map(ad),
        "olusturma": chrono::Local::now().format("%d.%m.%Y %H:%M").to_string(),
        "ozet": genel.json(), "kisiler": liste, "dosyalar": dosya_bilgi, "eksik": eksik,
    }))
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
}

impl Ozet {
    fn say(kr: &KisiRaporu) -> Ozet {
        let mut o = Ozet::default();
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
                Some("onayda") => o.onaya += 1,
                Some("iptal") => o.iptal += 1,
                _ => {}
            }
        }
        o.ertelenen = kr.ertelemeler.len();
        o
    }

    fn ekle(&mut self, b: &Ozet) {
        self.gonderilen += b.gonderilen;
        self.sonuclanan += b.sonuclanan;
        self.kabul += b.kabul;
        self.ret += b.ret;
        self.kismen += b.kismen;
        self.elle += b.elle;
        self.tamamlanan += b.tamamlanan;
        self.olumlu += b.olumlu;
        self.olumsuz += b.olumsuz;
        self.onaya += b.onaya;
        self.iptal += b.iptal;
        self.ertelenen += b.ertelenen;
    }

    fn json(&self) -> Value {
        json!({"gonderilen": self.gonderilen, "sonuclanan": self.sonuclanan, "kabul": self.kabul, "ret": self.ret, "kismen": self.kismen,
               "elle": self.elle, "tamamlanan": self.tamamlanan, "olumlu": self.olumlu, "olumsuz": self.olumsuz, "onaya": self.onaya,
               "iptal": self.iptal, "ertelenen": self.ertelenen})
    }
}

/// Raporu açanın görebileceği hâle getirir: üye yalnız kendi kişi kaydını görür (arşivden açılan rapor için).
pub fn suz(mut v: Value, personel: Option<&str>) -> Value {
    if let (Some(p), Some(l)) = (personel, v["kisiler"].as_array_mut()) {
        l.retain(|k| k["hesap"].as_str() == Some(p));
        let mut o = Ozet::default();
        for k in l.iter() {
            let s = &k["ozet"];
            let n = |a: &str| s[a].as_u64().unwrap_or(0) as usize;
            o.ekle(&Ozet {
                gonderilen: n("gonderilen"), sonuclanan: n("sonuclanan"), kabul: n("kabul"), ret: n("ret"), kismen: n("kismen"), elle: n("elle"),
                tamamlanan: n("tamamlanan"), olumlu: n("olumlu"), olumsuz: n("olumsuz"), onaya: n("onaya"), iptal: n("iptal"), ertelenen: n("ertelenen"),
            });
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

/// Rapordan PDF modeli ([`crate::dosya_pdf`] biçimi). `kok`: bağlantı kökü (geçersizse bağlantı konmaz).
pub fn pdf_modeli(v: &Value, kok: &str) -> Value {
    let kok_ok = kok_gecerli(kok);
    let dosyalar = &v["dosyalar"];
    let m = |x: &Value| x.as_str().unwrap_or("").to_string();
    let dosya_hucresi = |id: &Value, birim: &str, no: &str| -> Value {
        let (b, n) = match id.as_i64().map(|i| &dosyalar[i.to_string()]) {
            Some(d) if d.is_object() => (m(&d["birim"]), m(&d["dosya_no"])),
            _ => (birim.to_string(), no.to_string()),
        };
        let metin = if b.is_empty() { n } else { format!("{n}\n{b}") };
        match id.as_i64().filter(|_| kok_ok) {
            Some(i) => json!({"m": metin, "l": dosya_baglantisi(kok, i)}),
            None => json!(metin),
        }
    };
    let borclu = |id: &Value| id.as_i64().map(|i| m(&dosyalar[i.to_string()]["borclu"])).unwrap_or_default();
    let tarih = if v["bas"] == v["son"] { m(&v["bas_metin"]) } else { format!("{} – {}", m(&v["bas_metin"]), m(&v["son_metin"])) };
    let kim = v["personel_ad"].as_str().map(str::to_string).unwrap_or_else(|| "Bütün personel".into());
    let mut bloklar: Vec<Value> = Vec::new();
    let o = &v["ozet"];
    let n = |a: &str| o[a].as_u64().unwrap_or(0);
    bloklar.push(json!({"t": "kv", "s": [
        ["Gönderilen talep", n("gonderilen").to_string()],
        ["Sonuçlanan talep", format!("{} (kabul {}, ret {}, kısmen kabul {}, elle tamamlanan {})", n("sonuclanan"), n("kabul"), n("ret"), n("kismen"), n("elle"))],
        ["Tamamlanan iş", format!("{} (olumlu {}, olumsuz {})", n("tamamlanan"), n("olumlu"), n("olumsuz"))],
        ["Onaya gönderilen iş", n("onaya").to_string()],
        ["Ertelenen iş", n("ertelenen").to_string()],
        ["İptal edilen iş", n("iptal").to_string()],
    ]}));
    let kisiler = v["kisiler"].as_array().cloned().unwrap_or_default();
    if kisiler.is_empty() {
        bloklar.push(json!({"t": "p", "m": "Bu aralıkta rapora girecek iş yok."}));
    }
    for k in &kisiler {
        let ko = &k["ozet"];
        let kn = |a: &str| ko[a].as_u64().unwrap_or(0);
        bloklar.push(json!({"t": "h1", "m": m(&k["ad"])}));
        bloklar.push(json!({"t": "p", "k": true, "m": format!(
            "{} talep gönderildi · {} talep sonuçlandı (kabul {}, ret {}) · {} iş tamamlandı (olumlu {}, olumsuz {}) · {} iş ertelendi",
            kn("gonderilen"), kn("sonuclanan"), kn("kabul"), kn("ret"), kn("tamamlanan"), kn("olumlu"), kn("olumsuz"), kn("ertelenen"))}));
        let talepler = k["talepler"].as_array().cloned().unwrap_or_default();
        if !talepler.is_empty() {
            bloklar.push(json!({"t": "h2", "m": "Talepler"}));
            let satirlar: Vec<Value> = talepler
                .iter()
                .map(|t| {
                    let is = match (t["gonderildi"].as_bool(), t["sonuclandi"].as_bool()) {
                        (Some(true), Some(true)) => "Gönderildi, sonuçlandı",
                        (Some(true), _) => "Gönderildi",
                        _ => "Sonuçlandı",
                    };
                    let sonuc = if t["sonuc"].is_object() {
                        format!("{}\n{}", m(&t["sonuc"]["etiket"]), m(&t["sonuc"]["gun"]))
                    } else {
                        "Bekleniyor".to_string()
                    };
                    json!([dosya_hucresi(&t["dosya"], "", ""), borclu(&t["dosya"]), format!("{}\n{}", m(&t["tur"]), is), m(&t["gun"]),
                           m(&t["metin"]), sonuc, m(&t["sonuc"]["metin"])])
                })
                .collect();
            bloklar.push(json!({"t": "tablo", "b": ["Dosya", "Borçlu", "Talep", "Talep günü", "Talebin içeriği", "Sonuç", "Sonuç metni"],
                                "o": [11, 10, 10, 6, 26, 7, 26], "boyut": 7.0, "s": satirlar}));
        }
        let isler = k["isler"].as_array().cloned().unwrap_or_default();
        if !isler.is_empty() {
            bloklar.push(json!({"t": "h2", "m": "İş Listesi: tamamlanan, onaya gönderilen ve iptal edilen işler"}));
            let satirlar: Vec<Value> = isler
                .iter()
                .map(|i| {
                    let durum = match m(&i["sonuc_etiketi"]) {
                        s if s.is_empty() => m(&i["durum_etiket"]),
                        s => format!("{}\n{s}", m(&i["durum_etiket"])),
                    };
                    json!([dosya_hucresi(&i["dosya"], &m(&i["birim"]), &m(&i["dosya_no"])), m(&i["baslik"]), m(&i["zaman"]), durum, m(&i["not"])])
                })
                .collect();
            bloklar.push(json!({"t": "tablo", "b": ["Dosya", "İş", "Zaman", "Durum / sonuç", "Gerekçe / not"], "o": [12, 22, 8, 9, 30], "boyut": 7.5, "s": satirlar}));
        }
        let ert = k["ertelemeler"].as_array().cloned().unwrap_or_default();
        if !ert.is_empty() {
            bloklar.push(json!({"t": "h2", "m": "İş Listesi: ertelenen işler"}));
            let satirlar: Vec<Value> = ert
                .iter()
                .map(|e| {
                    let karar = match (m(&e["karar_veren"]), m(&e["karar_notu"])) {
                        (v, n) if v.is_empty() && n.is_empty() => m(&e["durum_etiket"]),
                        (v, n) if n.is_empty() => format!("{} ({v})", m(&e["durum_etiket"])),
                        (v, n) => format!("{} ({v}): {n}", m(&e["durum_etiket"])),
                    };
                    json!([dosya_hucresi(&e["dosya"], &m(&e["birim"]), &m(&e["dosya_no"])), m(&e["baslik"]), m(&e["zaman"]),
                           format!("{} → {}", m(&e["eski"]), m(&e["yeni"])), m(&e["gerekce"]), karar])
                })
                .collect();
            bloklar.push(json!({"t": "tablo", "b": ["Dosya", "İş", "Zaman", "Son gün", "Gerekçe", "Karar"], "o": [12, 18, 8, 10, 24, 12], "boyut": 7.5, "s": satirlar}));
        }
    }
    let eksik = v["eksik"].as_array().map_or(0, Vec::len);
    if eksik > 0 {
        bloklar.push(json!({"t": "p", "k": true, "m": format!(
            "{eksik} talebin ya da kararın metni UYAP'tan alınmadığı için yazılamadı (raporda talep adı ve sonuç görünür).")}));
    }
    if kok_ok {
        bloklar.push(json!({"t": "p", "k": true, "m": "Dosya numaraları bağlantıdır: program (ya da cokluuyap.com bağlantısı) bu tarayıcıda açıkken dosyanın penceresini açar."}));
    }
    json!({
        "baslik": format!("Günlük İş Raporu · {tarih}"),
        "alt": format!("{kim} · Hazırlanma: {}{}", m(&v["olusturma"]), if v["arsiv"] == json!(true) { " (gün sonu arşivi)" } else { "" }),
        "dosya_adi": format!("Gunluk_Is_Raporu_{}", m(&v["bas"])),
        "sayfa_alti": format!("Günlük İş Raporu {tarih}"),
        "bloklar": bloklar,
    })
}

/// Raporun PDF'i.
pub fn pdf(v: &Value, kok: &str) -> Result<Vec<u8>, String> {
    crate::dosya_pdf::uret(&pdf_modeli(v, kok))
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
    fn rapordan_pdf() {
        let v = json!({
            "bas": "2026-12-09", "son": "2026-12-09", "bas_metin": "09.12.2026", "son_metin": "09.12.2026", "personel_ad": null,
            "olusturma": "09.12.2026 18:30", "ozet": {"gonderilen": 1, "ret": 1, "sonuclanan": 1},
            "dosyalar": {"7": {"birim": "Ankara 1. İcra Dairesi", "dosya_no": "2026/5", "borclu": "ÖRNEK BORÇLU"}},
            "kisiler": [{"hesap": "a@b", "ad": "Ayşe Personel", "ozet": {"gonderilen": 1},
                "talepler": [{"dosya": 7, "tur": "Genel Talebi", "gun": "09.12.2026", "gonderildi": true, "sonuclandi": true, "metin": "Haczin kaldırılmasını talep ederim.",
                              "sonuc": {"kod": "ret", "etiket": "Ret", "gun": "09.12.2026", "metin": "Talebin reddine karar verildi."}}],
                "isler": [{"dosya": 7, "baslik": "Banka cevabı", "zaman": "09.12.2026 10:00", "durum_etiket": "Tamamlandı", "sonuc_etiketi": "Olumsuz", "not": "Hesapta para yok"}],
                "ertelemeler": []}],
            "eksik": [{"dosya": 7, "evrak": 3, "ne": "tensip"}],
        });
        let model = pdf_modeli(&v, "https://cokluuyap.com");
        let metin = model.to_string();
        assert!(metin.contains("Günlük İş Raporu · 09.12.2026") && metin.contains("Ayşe Personel") && metin.contains("Hesapta para yok"), "{metin}");
        assert!(metin.contains("https://cokluuyap.com/#cu-dosya=7") && metin.contains("ÖRNEK BORÇLU") && metin.contains("1 talebin ya da kararın metni"));
        let (xml, _) = crate::dosya_pdf::udf_icerigi(&model).unwrap();
        assert!(xml.contains("link=\"https://cokluuyap.com/#cu-dosya=7\""), "UDF'de bağlantı niteliği");
        let p = pdf(&v, "https://cokluuyap.com").unwrap();
        if let Ok(yol) = std::env::var("CU_RAPOR_PDF") {
            std::fs::write(yol, &p).unwrap();
        }
        let s = String::from_utf8_lossy(&p);
        assert!(s.starts_with("%PDF") && s.contains("/Subtype /Link") && s.contains("/URI (https://cokluuyap.com/#cu-dosya=7)"), "PDF'te tıklanır bağlantı");
        assert!(!pdf_modeli(&v, "javascript:x").to_string().contains("cu-dosya"), "geçersiz kökle bağlantı yok");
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
    let mut gorev = |baslik: &str, gizli: bool| -> i64 {
        c.query_one(
            "INSERT INTO gorev (baslik, son_tarih, sorumlu_id, olusturan_id, dosya_id, birim_adi, dosya_no, gizli) VALUES ($1, $5::text::date, $2, $2, $3, 'DENEME İCRA', '2026/951', $4) RETURNING id",
            &[&baslik, &uye, &dosya, &gizli, &gun0],
        )
        .unwrap()
        .get(0)
    };
    let g1 = gorev("Banka cevabını kontrol et", false);
    let g2 = gorev("Tebligat takibi", false);
    let g3 = gorev("Kişisel not", true);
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

    let k = |personel: Option<&str>, bakan: Option<&str>| Kapsam { bas: bugun, son: bugun, personel: personel.map(str::to_string), bakan: bakan.map(str::to_string) };
    // Üyenin kendi raporu: özel işi de görür.
    let v = rapor(c, &k(Some("rapor-uye@buro"), Some("rapor-uye@buro")), bugun).unwrap();
    let ki = &v["kisiler"][0];
    assert_eq!((ki["ad"].as_str(), ki["isler"].as_array().unwrap().len(), ki["ertelemeler"].as_array().unwrap().len()), (Some("Ayşe Personel"), 2, 1), "{v}");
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
}
