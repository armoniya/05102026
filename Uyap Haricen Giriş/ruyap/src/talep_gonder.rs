//! Dosya penceresi → Ne yapılacak → "Talep gönder" ve "Ödeme" (01.12.2026; kullanıcı onayı: iki aşamalı plan, 1. aşama).
//!
//! Talep gönder (UYAP dosya kartı → Borçlu Bilgileri → Talep Gönder; portal modülü 30065):
//!   - Talep türleri: `getPortalAvukatTalepList {dosyaId, islemTuru}` üç grup için (haciz 0, tebligat 1, genel 2). Seçenek
//!     listeleri yalnız o türler listede varsa: çalışma durumu (`getMaasHacziParams_brd {}`, 18), kapanma nedeni
//!     (`getDosyaKapatmaNedenleri_brd {dosyaTurKod}`, 26), mal tipi (`getPortalAvukatTalepMalTuruList_brd {}`, 36).
//!     Okuma işi: 3–6 istek (+ arama). Sonuç işin durumunda (`talep_turleri`), arayüz pencerede tutar.
//!   - Gönderim: sepet (aynı gruptaki talepler tek evrakta) → `getIcraTalepEvrakHazirla.uyap` → (önizlemede durur) →
//!     e-imza → `avukatIcraTalepEvrakiGonder.ajx` (grubun evrak türü; tutar = masrafların toplamı, e-barobirlik kart).
//!     Satırlar portalın form bileşenlerindeki gibi kurulur (`satir_kur`); 1. aşamada yalnız basit formlu türler
//!     ([`DESTEKLENEN`]); öbürleri arayüzde "UYAP'ta aç".
//! Ödeme (UYAP dosya kartı → Ödeme → "Mahkeme Tarafından Kaydedilmiş"; portal modülü 39163):
//!   - Liste: `dosya_odeme_bilgileri.ajx {dosyaId}` (kayitID, aciklama, yatirilanToplamMiktar, hmTahsilatTarih,
//!     tahsilatSatirDVOList). 2 istek (+ arama).
//!   - Ödeme: liste yeniden alınır, seçilen kayıtlar ve toplam tutar arayüzde onaylananla aynı mı denetlenir (değiştiyse
//!     ödenmez), sonra `dosya_odeme_islemleri_mahkeme_brd.ajx` JSON `{dosyaId, odemeTipi:"7", tahsilatList:"id,id",
//!     uyapId:null, vakifbankHesapBilgileri:"null"}` TEK atımla (yeniden denenmez: çift ödeme olmasın). Her deneme
//!     `dosya_odeme_kaydi`na yazılır.
//! "Genel" ödeme (harç / masraf / pul kalemi girerek) 1. aşamada yok: kalem biçimi icra dosyasında doğrulanmadı.

use serde_json::{json, Map, Value};

use crate::icra_guncelle::{dosya_istegi_at, kimlik_bayat_mi, kimlik_yenile, vt, Tarama, Uyap, AG_ONEKI, BORCLU_LISTESI};
use crate::icra_kesinlestirme::{eslesir, html_temizle, kisalt, kisi_kurum_id, neden, udf_mu, BizimBorclu, TALEP_GONDER, TALEP_HAZIRLA, TALEP_LISTESI};
use crate::icra_tebligat as teb;
use crate::maas_haczi_gonder::{gonderim_alanlari_grup, masraf, tutar_metni, Sonuc};

pub const CALISMA_DURUMLARI: &str = "getMaasHacziParams_brd.ajx";
pub const KAPANMA_NEDENLERI: &str = "getDosyaKapatmaNedenleri_brd.ajx";
pub const MAL_TURLERI: &str = "getPortalAvukatTalepMalTuruList_brd.ajx";
pub const ODEME_LISTESI: &str = "dosya_odeme_bilgileri.ajx";
pub const ODEME_MAHKEME: &str = "dosya_odeme_islemleri_mahkeme_brd.ajx";
/// Gönderim kaydına yazılan evrak metninin en çok uzunluğu (karakter; günlük iş raporu, şema 0048).
pub const EVRAK_METNI_SINIRI: usize = 6000;
pub const ODEME_E_BAROBIRLIK: &str = "7";
/// (grup kimliği, islemTuru, ad)
pub const GRUPLAR: [(&str, &str, &str); 3] = [("0", "haciz", "Haciz Talepleri"), ("1", "tebligat", "Tebligat Talepleri"), ("2", "genel", "Genel Talepler")];
/// 1. aşamada programın kendi formuyla gönderilen talep türleri (portalda formu basit olanlar).
pub const DESTEKLENEN: &[i64] = &[3, 13, 14, 15, 16, 17, 18, 19, 20, 21, 23, 26, 32, 33, 34, 35, 36, 37, 38, 39, 45, 46, 47];

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// Pencere işleri (tek dosya işinin parçası).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PencereIsi {
    pub talep_turleri: bool,
    pub talep: Option<TalepIstegi>,
    pub odeme_listesi: bool,
    pub odeme: Option<OdemeIstegi>,
}

impl PencereIsi {
    pub fn var(&self) -> bool {
        self.talep_turleri || self.talep.is_some() || self.odeme_listesi || self.odeme.is_some()
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TalepIstegi {
    pub bag: i64,
    pub grup: String,
    pub satirlar: Vec<Value>,
    pub onizleme: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct OdemeIstegi {
    pub kayitlar: Vec<i64>,
    pub tutar: f64,
}

pub fn istek_coz(g: &Value) -> Result<PencereIsi, String> {
    let mut p = PencereIsi { talep_turleri: g["talep_turleri"].as_bool().unwrap_or(false), odeme_listesi: g["odeme_listesi"].as_bool().unwrap_or(false), ..Default::default() };
    let t = &g["talep"];
    if !t.is_null() {
        let bag = t["bag"].as_i64().filter(|b| *b > 0).ok_or("Talep: borçlu seçilmedi.")?;
        let grup = teb::metin(t, "grup");
        if !GRUPLAR.iter().any(|x| x.0 == grup) {
            return Err("Talep: grup geçersiz.".into());
        }
        let satirlar = t["satirlar"].as_array().cloned().unwrap_or_default();
        if satirlar.is_empty() || satirlar.len() > 20 {
            return Err("Talep: sepet boş.".into());
        }
        p.talep = Some(TalepIstegi { bag, grup, satirlar, onizleme: t["onizleme"].as_bool().unwrap_or(false) });
    }
    let o = &g["odeme"];
    if !o.is_null() {
        let mut kayitlar: Vec<i64> = o["kayitlar"].as_array().map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
        kayitlar.sort_unstable();
        kayitlar.dedup();
        let tutar = o["tutar"].as_f64().filter(|x| *x > 0.0).ok_or("Ödeme: tutar yok.")?;
        if kayitlar.is_empty() {
            return Err("Ödeme: kalem seçilmedi.".into());
        }
        p.odeme = Some(OdemeIstegi { kayitlar, tutar });
    }
    Ok(p)
}

// ── Talep satırları (portalın form bileşenleri; saf, testli) ─────────────────────────────────────

fn alan(girdi: &Value, a: &str) -> String {
    teb::metin(girdi, a).trim().to_string()
}

fn tarih_gecerli(s: &str) -> bool {
    let p: Vec<&str> = s.split('.').collect();
    p.len() == 3 && p[0].len() == 2 && p[1].len() == 2 && p[2].len() == 4 && p.iter().all(|x| x.chars().all(|c| c.is_ascii_digit()))
}

fn alanlar(l: &[(&str, &str)]) -> Value {
    Value::Array(l.iter().map(|(id, title)| json!({"id": id, "title": title})).collect())
}

/// Portalın sepet satırı: talep türünün kopyası + formun alanları + masraf + `fields`. Girdi (arayüzden):
/// `aciklama`, `hesap_kime_ait` (A | V), `iban` (24 rakam), `plaka`, `secim` {value, name}, `tarih` (gg.aa.yyyy),
/// `tutar` (sayı), `belge_tip` ("0" | "1").
pub fn satir_kur(tur: &Value, girdi: &Value) -> Result<Value, String> {
    let kod = tur["talepKodu"].as_i64().ok_or("talep türünün kodu yok")?;
    if !DESTEKLENEN.contains(&kod) {
        return Err(format!("{} programdan gönderilmiyor (UYAP'ta açın)", teb::metin(tur, "talepAdi")));
    }
    let mut r = tur.clone();
    let aciklama = alan(girdi, "aciklama");
    if aciklama.chars().count() > 250 {
        return Err("açıklama en çok 250 karakter".into());
    }
    let m = masraf(tur);
    r["masraf"] = json!(m);
    let secim = |ne: &str| -> Result<(Value, String), String> {
        let s = &girdi["secim"];
        let ad = teb::metin(s, "name");
        if s.get("value").is_none_or(Value::is_null) || ad.is_empty() {
            return Err(format!("{ne} seçilmedi"));
        }
        Ok((s["value"].clone(), ad))
    };
    let tarih = |ne: &str| -> Result<String, String> {
        let t = alan(girdi, "tarih");
        if tarih_gecerli(&t) { Ok(t) } else { Err(format!("{ne} gg.aa.yyyy biçiminde girilmeli")) }
    };
    match kod {
        3 => {
            r["fields"] = alanlar(&[("", "")]);
            r["sorguId"] = json!(0);
        }
        13 | 21 | 32 | 33 | 34 | 38 | 45 | 46 | 47 => {
            r["aciklama"] = json!(aciklama);
            r["fields"] = alanlar(&[("aciklama", "Açıklama")]);
        }
        14 | 15 | 37 => {
            let kime = alan(girdi, "hesap_kime_ait");
            let metin = match kime.as_str() {
                "A" => "Alacaklı",
                "V" => "Vekil",
                _ => return Err("hesabın kime ait olduğu seçilmedi".into()),
            };
            let iban: String = alan(girdi, "iban").chars().filter(|c| c.is_ascii_digit()).collect();
            if iban.len() != 24 {
                return Err("IBAN, TR'den sonra 24 rakam olmalı".into());
            }
            r["hesapKimeAit"] = json!(kime);
            r["hesapKimeAitText"] = json!(metin);
            r["ibanNo"] = json!(format!("TR{iban}"));
            r["fields"] = alanlar(&[("hesapKimeAitText", "Hesap Kime Ait"), ("ibanNo", "IBAN No")]);
        }
        16 | 17 => {
            let plaka = alan(girdi, "plaka").to_uppercase();
            if plaka.is_empty() || plaka.chars().count() > 12 {
                return Err("plaka girilmeli (en çok 12 karakter)".into());
            }
            r["plaka"] = json!(plaka);
            r["fields"] = alanlar(&[("plaka", "Plaka")]);
        }
        18 => {
            let (v, ad) = secim("çalışma durumu")?;
            let vs = match &v { Value::String(s) => s.clone(), x => x.to_string() };
            r["calismaDurumu"] = v;
            r["calismaDurumuAciklama"] = json!(ad);
            r["aciklama"] = json!(aciklama);
            r["masraf"] = json!(if vs == "2" || vs == "3" { 0.0 } else { m });
            r["fields"] = alanlar(&[("calismaDurumuAciklama", "Çalışma Durumu"), ("aciklama", "Açıklama")]);
        }
        19 | 20 => {
            r["hacizTarihi"] = json!(tarih("haciz tarihi")?);
            if kod == 19 {
                r["aciklama"] = json!(aciklama);
                r["fields"] = alanlar(&[("hacizTarihi", "Haciz Tarihi"), ("aciklama", "Açıklama")]);
            } else {
                r["fields"] = alanlar(&[("hacizTarihi", "Haciz Tarihi")]);
            }
        }
        23 => {
            r["aciklama"] = json!(aciklama);
            r["tarafList"] = json!("");
            r["fields"] = alanlar(&[("aciklama", "Açıklama"), ("tarafList", "Takip Kesinleşmiş Diğer Borçlu Seç")]);
        }
        26 => {
            let (v, ad) = secim("kapanma nedeni")?;
            r["kapanmaId"] = v;
            r["kapanmaAdi"] = json!(ad);
            r["aciklama"] = json!(aciklama);
            r["fields"] = alanlar(&[("kapanmaAdi", "KapanmaNedeni"), ("aciklama", "Açıklama")]);
        }
        35 => {
            let b = alan(girdi, "belge_tip");
            let metin = match b.as_str() {
                "0" => "Geçici Rehin Açığı",
                "1" => "Kesin Rehin Açığı",
                _ => return Err("belge tipi seçilmedi".into()),
            };
            r["belgeTip"] = json!(b);
            r["belgeTipAciklama"] = json!(metin);
            r["aciklama"] = json!(aciklama);
            r["fields"] = alanlar(&[("belgeTipAciklama", "Belge Tipi"), ("aciklama", "Açıklama")]);
        }
        36 => {
            let (v, ad) = secim("mal tipi")?;
            r["aciklama"] = json!(aciklama);
            r["malTip"] = v;
            r["malTipAciklama"] = json!(ad);
            r["fields"] = alanlar(&[("aciklama", "Açıklama"), ("malTipAciklama", "Mal Tip")]);
        }
        39 => {
            let tutar = girdi["tutar"].as_f64().filter(|x| *x > 0.0).ok_or("tahsilat tutarı girilmeli")?;
            r["tahsilatTarihi"] = json!(tarih("tahsilat tarihi")?);
            r["tahsilatTutari"] = json!(tutar);
            r["aciklama"] = json!(aciklama);
            r["fields"] = alanlar(&[("tahsilatTarihi", "Tahsilat Tarihi"), ("tahsilatTutari", "Tahsilat Tutarı"), ("aciklama", "Açıklama")]);
            r["moneyFormatlanacaklar"] = json!(["tahsilatTutari"]);
        }
        _ => unreachable!(),
    }
    Ok(r)
}

/// Sepetin satırları; aynı kodlu posta çeki talebi bir kez (portal: "Bu talep daha önce eklenmiştir!").
pub fn sepet_kur(turler: &[Value], grup: &str, girdiler: &[Value]) -> Result<(Vec<Value>, f64), String> {
    let mut l: Vec<Value> = Vec::new();
    for (i, g) in girdiler.iter().enumerate() {
        let kod = g["kod"].as_i64().ok_or("sepette kodsuz satır")?;
        let tur = turler.iter().find(|x| x["talepKodu"].as_i64() == Some(kod)).ok_or_else(|| format!("{kod} kodlu talep UYAP'ın bu dosyadaki listesinde yok"))?;
        if teb::metin(tur, "grupKodu") != grup && tur["grupKodu"].as_i64().map(|x| x.to_string()).as_deref() != Some(grup) {
            return Err(format!("{} bu grupta değil", teb::metin(tur, "talepAdi")));
        }
        if kod == 3 && l.iter().any(|x| x["talepKodu"].as_i64() == Some(3)) {
            return Err("posta çeki talebi sepette zaten var".into());
        }
        let mut r = satir_kur(tur, g).map_err(|e| format!("{}: {e}", teb::metin(tur, "talepAdi")))?;
        r["id"] = json!(i);
        l.push(r);
    }
    let toplam = l.iter().map(|r| r["masraf"].as_f64().unwrap_or(0.0)).sum::<f64>();
    Ok((l, (toplam * 100.0).round() / 100.0))
}

/// Talep listesinin arayüz için sade hâli.
fn tur_ozeti(grup: &str, x: &Value) -> Value {
    let kod = x["talepKodu"].as_i64().unwrap_or(-1);
    let kisa = teb::metin(x, "talepKisaAdi");
    json!({"grup": grup, "kod": kod, "ad": if kisa.is_empty() { teb::metin(x, "talepAdi") } else { kisa }, "uzun_ad": teb::metin(x, "talepAdi"),
           "masraf": masraf(x), "destek": DESTEKLENEN.contains(&kod)})
}

fn secenekler(v: &Option<Value>) -> Vec<Value> {
    let l = match v {
        Some(Value::Array(a)) => a.clone(),
        Some(Value::Object(o)) => o.values().find_map(|x| x.as_array().cloned()).unwrap_or_default(),
        _ => Vec::new(),
    };
    l.into_iter().filter(|x| x.get("value").is_some() && !teb::metin(x, "name").is_empty()).map(|x| json!({"value": x["value"], "name": x["name"]})).collect()
}

/// Mahkemenin kaydettiği ödeme listesinin sade hâli.
pub fn odeme_ozeti(v: &Value) -> Vec<Value> {
    let l = match v {
        Value::Array(a) => a.clone(),
        Value::Object(o) => o.values().find_map(|x| x.as_array().cloned()).unwrap_or_default(),
        _ => Vec::new(),
    };
    l.iter()
        .filter_map(|x| {
            let kayit = x["kayitID"].as_i64().or_else(|| teb::metin(x, "kayitID").parse().ok())?;
            let tutar = x["yatirilanToplamMiktar"].as_f64().or_else(|| teb::metin(x, "yatirilanToplamMiktar").replace(',', ".").parse().ok()).unwrap_or(0.0);
            let kalemler: Vec<Value> = x["tahsilatSatirDVOList"].as_array().cloned().unwrap_or_default().iter()
                .map(|k| json!({"ad": teb::metin(k, "harcMasrafAdi"), "adet": k["adet"], "miktar": k["yatirilanMiktar"],
                                "tur": if teb::metin(k, "harcmiMasrafmi") == "H" { "Harç" } else { "Masraf" }}))
                .collect();
            Some(json!({"kayit": kayit, "aciklama": teb::metin(x, "aciklama"), "tutar": tutar, "tarih": x["hmTahsilatTarih"], "kalemler": kalemler}))
        })
        .collect()
}

// ── UYAP adımları ────────────────────────────────────────────────────────────────────────────────

async fn turler_oku<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, etiket: &str) -> Result<(), String> {
    t.asama("talep_turleri", 3);
    let mut l: Vec<Value> = Vec::new();
    let mut kodlar: Vec<i64> = Vec::new();
    let mut uyari: Vec<String> = Vec::new();
    for (g, islem, ad) in GRUPLAR {
        t.mesaj_yaz(format!("{etiket}: {ad} alınıyor…"));
        match dosya_istegi_at(t, u, TALEP_LISTESI, dosya, uyap_id, json!({"islemTuru": islem})).await? {
            Some(Value::Array(a)) => a.iter().for_each(|x| {
                kodlar.push(x["talepKodu"].as_i64().unwrap_or(-1));
                l.push(tur_ozeti(g, x));
            }),
            v => uyari.push(format!("{ad} alınamadı ({})", neden(&v))),
        }
        t.ind.iptal_kontrol()?;
    }
    let mut sec = Map::new();
    if kodlar.contains(&18) {
        sec.insert("calisma".into(), Value::Array(secenekler(&u.post(CALISMA_DURUMLARI, json!({})).await?)));
    }
    if kodlar.contains(&26) {
        let tur_kod: i32 = vt(move |c| {
            Ok(c.query_opt("SELECT tur_kod FROM dosya WHERE id = $1", &[&dosya]).map_err(hata)?.map(|s| s.get::<_, i32>(0)).unwrap_or(0))
        })
        .await?;
        sec.insert("kapanma".into(), Value::Array(secenekler(&u.post(KAPANMA_NEDENLERI, json!({"dosyaTurKod": tur_kod})).await?)));
    }
    if kodlar.contains(&36) {
        sec.insert("mal".into(), Value::Array(secenekler(&u.post(MAL_TURLERI, json!({})).await?)));
    }
    let n = l.len();
    let mut g = t.inner.lock().unwrap();
    g.talep_turleri = json!({"turler": l, "secenekler": sec, "uyarilar": uyari, "zaman": chrono::Local::now().format("%d.%m.%Y %H:%M").to_string()});
    g.rapor.push(format!("✔ {n} talep türü alındı."));
    for x in uyari {
        g.uyarilar.push(format!("{etiket}: {x}"));
    }
    g.maas_sonuc = format!("{etiket}: {n} talep türü UYAP'tan alındı.");
    Ok(())
}

/// Sepeti gönderir. Döner: (sonuç, talep adları, tutar, evrak metni). Dış hata: ağ (okumada), iptal, e-imza.
async fn talep_gonder<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, dosya_no: &str, borclu: &BizimBorclu, ist: &TalepIstegi) -> Result<(Sonuc, Vec<String>, Option<f64>, String), String> {
    use Sonuc::*;
    let bos = |s: Sonuc| Ok((s, Vec::new(), None, String::new()));
    let (_, islem, grup_adi) = GRUPLAR.iter().find(|x| x.0 == ist.grup).copied().unwrap_or(GRUPLAR[2]);
    t.mesaj_yaz(format!("{}: borçlu listesi alınıyor…", borclu.ad));
    let liste = match dosya_istegi_at(t, u, BORCLU_LISTESI, dosya, uyap_id, json!({})).await? {
        Some(Value::Array(a)) => a,
        v => return bos(Red(format!("UYAP borçlu listesi alınamadı ({})", neden(&v)))),
    };
    let adaylar: Vec<&Value> = liste.iter().filter(|r| r.is_object() && eslesir(borclu, r)).collect();
    let kkid = match adaylar.as_slice() {
        [r] => match kisi_kurum_id(r) {
            Some(k) => k,
            None => return bos(Engel("UYAP borçlu kaydında kişi / kurum kimliği yok".into())),
        },
        [] => return bos(Engel("borçlu UYAP'ın borçlu listesinde eşleşmedi".into())),
        _ => return bos(Engel("UYAP'ın borçlu listesinde bu borçluya birden çok kayıt uyuyor".into())),
    };
    let turler = match dosya_istegi_at(t, u, TALEP_LISTESI, dosya, uyap_id, json!({"islemTuru": islem})).await? {
        Some(Value::Array(a)) => a,
        v => return bos(Red(format!("UYAP {} alınamadı ({})", grup_adi.to_lowercase(), neden(&v)))),
    };
    let (satirlar, tutar) = match sepet_kur(&turler, &ist.grup, &ist.satirlar) {
        Ok(x) => x,
        Err(e) => return bos(Engel(e)),
    };
    let adlar: Vec<String> = satirlar.iter().map(|r| teb::metin(r, "talepAdi")).collect();
    let bilgiler = Value::Array(satirlar).to_string();
    t.mesaj_yaz(format!("{}: talep evrakı hazırlanıyor…", borclu.ad));
    let govde = |id: &str| json!({"dosyaId": id, "filename": dosya_no, "kisiKurumId": kkid, "talepBilgileri": bilgiler});
    let (mut st, mut udf) = u.post_ham(TALEP_HAZIRLA, govde(uyap_id)).await?;
    if !udf_mu(st, &udf) && kimlik_bayat_mi(&String::from_utf8_lossy(&udf)) {
        if let Some(yeni) = kimlik_yenile(t, u, dosya, uyap_id).await? {
            *uyap_id = yeni;
            (st, udf) = u.post_ham(TALEP_HAZIRLA, govde(uyap_id)).await?;
        }
    }
    if !udf_mu(st, &udf) {
        return Ok((Red(format!("UYAP talep evrakını hazırlamadı (HTTP {st}): {}", kisalt(&udf))), adlar, Some(tutar), String::new()));
    }
    // UYAP evrakı çoğunlukla zip (UDF) verir, kimi zaman düz XML: `udf_mu` ikisini de kabul ettiğinden okuma da ikisini okur.
    let metin = crate::udf_oku::oku_her_bicim(&udf).map(|x| x.metin).unwrap_or_default();
    let ozet: String = metin.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(EVRAK_METNI_SINIRI).collect();
    if ozet.chars().count() < 20 {
        let yer = okunamayan_evraki_sakla(dosya_no, &udf).map(|p| format!(" Evrak incelenmek üzere saklandı: {}", p.display())).unwrap_or_default();
        return Ok((Red(format!("UYAP'ın hazırladığı evrakın metni okunamadı; gönderilmedi.{yer}")), adlar, Some(tutar), ozet));
    }
    if ist.onizleme {
        return Ok((Engel("önizleme: talep hazırlandı, gönderilmedi".into()), adlar, Some(tutar), ozet));
    }
    let ad = format!("{}_Talep", dosya_no.replace(['/', '\\'], "_"));
    t.mesaj_yaz(format!("{}: talep e-imzayla imzalanıyor…", borclu.ad));
    let imzali = u.imzala(udf, format!("{ad}.udf")).await.map_err(|e| format!("{e}. Talep gönderilmedi."))?;
    t.mesaj_yaz(format!("{}: talep gönderiliyor ({} TL)…", borclu.ad, tutar_metni(tutar)));
    let imzali_ad = format!("{ad}_imzali.udf");
    let s = match u.yukle(TALEP_GONDER, gonderim_alanlari_grup(&ist.grup, uyap_id, kkid, tutar, &bilgiler, &imzali_ad, imzali)).await {
        Ok(Some(v)) if teb::metin(&v, "type") == "success" => Gonderildi(html_temizle(&teb::metin(&v, "message"))),
        Ok(v) => {
            let m = v.as_ref().map(|v| html_temizle(&teb::metin(v, "message"))).filter(|m| !m.is_empty()).unwrap_or_else(|| neden(&v));
            Red(format!("UYAP gönderimi kabul etmedi: {m}"))
        }
        Err(e) if e.starts_with(AG_ONEKI) => Belirsiz(e.trim_start_matches(AG_ONEKI).to_string()),
        Err(e) => return Err(e),
    };
    Ok((s, adlar, Some(tutar), ozet))
}

/// Metni okunamayan talep evrakını `CokluUyap/tani/` altına yazar (hatanın nedeni ancak evrakın kendisinden anlaşılır).
fn okunamayan_evraki_sakla(dosya_no: &str, bayt: &[u8]) -> Option<std::path::PathBuf> {
    let dizin = crate::veritabani::kok_dizin().join("tani");
    std::fs::create_dir_all(&dizin).ok()?;
    let uzanti = if bayt.starts_with(b"PK") { "udf" } else { "xml" };
    let ad = format!("talep_{}_{}.{uzanti}", dosya_no.replace(['/', '\\'], "_"), chrono::Local::now().format("%Y%m%d_%H%M%S"));
    let yol = dizin.join(ad);
    std::fs::write(&yol, bayt).ok()?;
    Some(yol)
}

async fn odeme_listesi_oku<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, etiket: &str) -> Result<Option<Vec<Value>>, String> {
    t.mesaj_yaz(format!("{etiket}: mahkemenin kaydettiği harç ve masraflar alınıyor…"));
    let v = dosya_istegi_at(t, u, ODEME_LISTESI, dosya, uyap_id, json!({})).await?;
    if let Some(neden) = crate::icra_guncelle::sayfa_gecersiz(&v) {
        t.uyari(format!("{etiket}: ödeme listesi alınamadı ({neden})."));
        return Ok(None);
    }
    Ok(Some(odeme_ozeti(&v.unwrap_or(Value::Null))))
}

/// Seçilen kalemleri öder. Döner: (sonuç, tutar). Liste değiştiyse ödenmez.
async fn ode<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, etiket: &str, ist: &OdemeIstegi) -> Result<(Sonuc, f64), String> {
    use Sonuc::*;
    let Some(l) = odeme_listesi_oku(t, u, dosya, uyap_id, etiket).await? else {
        return Ok((Red("ödeme listesi yeniden alınamadı; ödenmedi".into()), ist.tutar));
    };
    let secili: Vec<&Value> = l.iter().filter(|x| x["kayit"].as_i64().is_some_and(|k| ist.kayitlar.contains(&k))).collect();
    if secili.len() != ist.kayitlar.len() {
        return Ok((Engel("seçilen kalemlerden bazıları artık UYAP'ın listesinde yok (ödenmiş olabilir); ödenmedi, listeyi yeniden alın".into()), ist.tutar));
    }
    let toplam = (secili.iter().map(|x| x["tutar"].as_f64().unwrap_or(0.0)).sum::<f64>() * 100.0).round() / 100.0;
    if (toplam - ist.tutar).abs() > 0.005 {
        return Ok((Engel(format!("tutar değişti (onaylanan {} TL, UYAP'ta şimdi {} TL); ödenmedi, listeyi yeniden alın", tutar_metni(ist.tutar), tutar_metni(toplam))), ist.tutar));
    }
    let liste = ist.kayitlar.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(",");
    t.mesaj_yaz(format!("{etiket}: {} TL ödeniyor (e-barobirlik kart)…", tutar_metni(toplam)));
    let govde = json!({"dosyaId": uyap_id.as_str(), "odemeTipi": ODEME_E_BAROBIRLIK, "tahsilatList": liste, "uyapId": Value::Null, "vakifbankHesapBilgileri": "null"});
    let s = match u.post_tek(ODEME_MAHKEME, govde).await {
        Ok(Some(v)) if teb::metin(&v, "type") == "success" => Gonderildi(html_temizle(&teb::metin(&v, "message"))),
        Ok(v) => {
            let m = v.as_ref().map(|v| html_temizle(&teb::metin(v, "message"))).filter(|m| !m.is_empty()).unwrap_or_else(|| neden(&v));
            Red(format!("UYAP ödemeyi kabul etmedi: {m}"))
        }
        Err(e) if e.starts_with(AG_ONEKI) => Belirsiz(e.trim_start_matches(AG_ONEKI).to_string()),
        Err(e) => return Err(e),
    };
    Ok((s, toplam))
}

fn kod_mesaj(s: &Sonuc) -> (&'static str, String) {
    match s {
        Sonuc::Gonderildi(m) => ("gonderildi", m.clone()),
        Sonuc::Red(m) => ("red", m.clone()),
        Sonuc::Engel(m) => ("engel", m.clone()),
        Sonuc::Belirsiz(m) => ("belirsiz", m.clone()),
    }
}

/// Tek dosya işinin pencere adımı: talep türleri, talep gönderimi, ödeme listesi, ödeme.
pub(crate) async fn adim<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, etiket: &str, p: &PencereIsi) -> Result<(), String> {
    if p.talep_turleri {
        turler_oku(t, u, dosya, uyap_id, etiket).await?;
    }
    if p.odeme_listesi {
        t.asama("odeme", 1);
        if let Some(l) = odeme_listesi_oku(t, u, dosya, uyap_id, etiket).await? {
            let toplam: f64 = l.iter().map(|x| x["tutar"].as_f64().unwrap_or(0.0)).sum();
            let mut g = t.inner.lock().unwrap();
            g.maas_sonuc = if l.is_empty() {
                format!("{etiket}: mahkemenin kaydettiği ödenecek harç / masraf yok.")
            } else {
                format!("{etiket}: mahkemenin kaydettiği {} ödeme kalemi (toplam {} TL).", l.len(), tutar_metni((toplam * 100.0).round() / 100.0))
            };
            g.odeme_kalemleri = json!({"kalemler": l, "zaman": chrono::Local::now().format("%d.%m.%Y %H:%M").to_string()});
        }
    }
    if let Some(ist) = &p.talep {
        let i2 = ist.clone();
        let (borclu, dosya_no) = vt(move |c| {
            let b = crate::icra_kesinlestirme::dosya_borclulari(c, dosya)?.into_iter().find(|b| b.bag == i2.bag).ok_or("Borçlu bu dosyada bulunamadı.")?;
            let no: String = c.query_one("SELECT dosya_no FROM dosya WHERE id = $1", &[&dosya]).map_err(hata)?.get(0);
            Ok((b, no))
        })
        .await?;
        t.asama("talep", 1);
        let sonuc = talep_gonder(t, u, dosya, uyap_id, &dosya_no, &borclu, ist).await;
        let (s, adlar, tutar, ozet) = match &sonuc {
            Ok(x) => x.clone(),
            Err(e) => (Sonuc::Engel(e.clone()), Vec::new(), None, String::new()),
        };
        let (kod, mesaj) = kod_mesaj(&s);
        if !ist.onizleme {
            let yazan = t.yapan();
            let konu: String = adlar.join(", ").chars().take(400).collect();
            let kodlar: String = ist.satirlar.iter().filter_map(|x| x["kod"].as_i64()).map(|k| k.to_string()).collect::<Vec<_>>().join(",");
            let bag = borclu.bag;
            // Günlük iş raporu: UYAP'ın hazırladığı evrakın metni (şema 0048); rapor istek atmadan talebin içeriğini gösterir.
            let evrak_metni = ozet.clone();
            vt(move |c| {
                c.execute(
                    "INSERT INTO haciz_talebi_gonderim (dosya_id, dosyataraf_id, kalem, konu, konu_anahtari, sonuc, mesaj, tutar, yazan, evrak_metni)
                     VALUES ($1, $2, 'talep', $3, $4, $5, $6, ($7::float8)::numeric(12,2), $8, $9)",
                    &[&dosya, &bag, &konu, &kodlar, &kod, &mesaj, &tutar, &yazan, &evrak_metni],
                )
                .map(|_| ())
                .map_err(hata)
            })
            .await?;
        }
        let tl = tutar.map(|x| format!(", {} TL", tutar_metni(x))).unwrap_or_default();
        let ad = adlar.join(", ");
        let satir = match &s {
            _ if ist.onizleme && matches!(s, Sonuc::Engel(_)) && !ozet.is_empty() => format!("✔ {etiket}: talep hazırlandı, GÖNDERİLMEDİ (önizleme): {ad}{tl}. Evrak metni: {}", ozet.chars().take(900).collect::<String>()),
            Sonuc::Gonderildi(m) => format!("✔ {etiket}: talep gönderildi: {ad}{tl}.{}", if m.is_empty() { String::new() } else { format!(" UYAP: {m}") }),
            Sonuc::Red(m) => format!("✘ {etiket}: talep gönderilemedi — {m}."),
            Sonuc::Engel(m) => format!("✘ {etiket}: talep gönderilmedi — {m}."),
            Sonuc::Belirsiz(m) => format!("? {etiket}: gönderim sırasında bağlantı koptu ({m}); talebin UYAP'a ulaşıp ulaşmadığı bilinmiyor — evrak listesinden kontrol edin."),
        };
        let mut g = t.inner.lock().unwrap();
        g.rapor.push(satir.clone());
        g.maas_sonuc = satir.trim_start_matches(['✔', '✘', '?', ' ']).chars().take(400).collect();
        drop(g);
        sonuc?;
    }
    if let Some(ist) = &p.odeme {
        t.asama("odeme", 1);
        let sonuc = ode(t, u, dosya, uyap_id, etiket, ist).await;
        let (s, tutar) = match &sonuc {
            Ok(x) => x.clone(),
            Err(e) => (Sonuc::Engel(e.clone()), ist.tutar),
        };
        let (kod, mesaj) = kod_mesaj(&s);
        let yazan = t.yapan();
        let kayitlar = ist.kayitlar.clone();
        let m2 = mesaj.clone();
        vt(move |c| {
            c.execute(
                "INSERT INTO dosya_odeme_kaydi (dosya_id, tur, kayitlar, tutar, odeme_tipi, sonuc, mesaj, yazan)
                 VALUES ($1, 'mahkeme', $2, ($3::float8)::numeric(12,2), $4, $5, $6, $7)",
                &[&dosya, &kayitlar, &tutar, &ODEME_E_BAROBIRLIK, &kod, &m2, &yazan],
            )
            .map(|_| ())
            .map_err(hata)
        })
        .await?;
        let satir = match &s {
            Sonuc::Gonderildi(m) => format!("✔ {etiket}: {} TL harç / masraf ödendi (e-barobirlik kart).{}", tutar_metni(tutar), if m.is_empty() { String::new() } else { format!(" UYAP: {m}") }),
            Sonuc::Red(m) => format!("✘ {etiket}: ödeme yapılamadı — {m}."),
            Sonuc::Engel(m) => format!("✘ {etiket}: ödeme yapılmadı — {m}."),
            Sonuc::Belirsiz(m) => format!("? {etiket}: ödeme sırasında bağlantı koptu ({m}); ödemenin yapılıp yapılmadığı bilinmiyor — UYAP'ta Tahsilat / Reddiyat bilgilerinden kontrol edin, yeniden ödemeden önce mutlaka bakın."),
        };
        let mut g = t.inner.lock().unwrap();
        g.rapor.push(satir.clone());
        g.maas_sonuc = satir.trim_start_matches(['✔', '✘', '?', ' ']).chars().take(400).collect();
        if matches!(s, Sonuc::Gonderildi(_)) {
            g.odeme_kalemleri = Value::Null;
        }
        drop(g);
        sonuc?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tur(kod: i64, grup: i64, masraf: f64) -> Value {
        json!({"talepKodu": kod, "talepAdi": format!("Talep {kod}"), "talepKisaAdi": format!("T{kod}"), "talepMasrafi": masraf, "grupKodu": grup, "className": "X"})
    }

    #[test]
    fn satirlar_portal_bicimi() {
        let r = satir_kur(&tur(13, 2, 0.0), &json!({"aciklama": "Dosya hesabının yapılmasını talep ederim."})).unwrap();
        assert_eq!((r["aciklama"].clone(), r["fields"][0]["id"].clone(), r["className"].clone()), (json!("Dosya hesabının yapılmasını talep ederim."), json!("aciklama"), json!("X")));
        let r = satir_kur(&tur(14, 2, 0.0), &json!({"hesap_kime_ait": "V", "iban": "TR12 0006 2000 0000 0000 0000 01"})).unwrap();
        assert_eq!((r["ibanNo"].clone(), r["hesapKimeAitText"].clone()), (json!("TR120006200000000000000001"), json!("Vekil")));
        assert!(satir_kur(&tur(14, 2, 0.0), &json!({"hesap_kime_ait": "V", "iban": "TR12"})).is_err());
        let r = satir_kur(&tur(18, 2, 50.0), &json!({"secim": {"value": "2", "name": "Emekli"}, "aciklama": ""})).unwrap();
        assert_eq!((r["calismaDurumu"].clone(), r["masraf"].clone()), (json!("2"), json!(0.0)), "emeklide masraf yok");
        assert!(satir_kur(&tur(19, 2, 0.0), &json!({"tarih": "5.12.2026"})).is_err(), "sıfır dolgulu gg.aa.yyyy");
        let r = satir_kur(&tur(20, 2, 0.0), &json!({"tarih": "05.12.2026"})).unwrap();
        assert_eq!((r["hacizTarihi"].clone(), r["fields"].as_array().unwrap().len()), (json!("05.12.2026"), 1));
        let r = satir_kur(&tur(26, 2, 0.0), &json!({"secim": {"value": 7, "name": "Haricen Tahsil"}})).unwrap();
        assert_eq!((r["kapanmaId"].clone(), r["kapanmaAdi"].clone(), r["fields"][0]["title"].clone()), (json!(7), json!("Haricen Tahsil"), json!("KapanmaNedeni")));
        let r = satir_kur(&tur(36, 2, 0.0), &json!({"secim": {"value": 0, "name": "Taşınır"}, "aciklama": "x"})).unwrap();
        assert_eq!((r["malTip"].clone(), r["fields"][0]["id"].clone()), (json!(0), json!("aciklama")), "mal tipi 0 geçerli; fields sırası portaldaki gibi");
        let r = satir_kur(&tur(39, 2, 0.0), &json!({"tarih": "01.12.2026", "tutar": 1500.5, "aciklama": ""})).unwrap();
        assert_eq!((r["tahsilatTutari"].clone(), r["moneyFormatlanacaklar"].clone()), (json!(1500.5), json!(["tahsilatTutari"])));
        assert!(satir_kur(&tur(0, 0, 0.0), &json!({})).is_err(), "araç haczi formu 1. aşamada yok");
        let r = satir_kur(&tur(3, 0, 2.9), &json!({})).unwrap();
        assert_eq!((r["sorguId"].clone(), r["masraf"].clone()), (json!(0), json!(2.9)));
    }

    #[test]
    fn sepet_ve_istek() {
        let turler = vec![tur(13, 2, 0.0), tur(16, 2, 12.5), tur(3, 0, 2.9)];
        let (l, toplam) = sepet_kur(&turler, "2", &[json!({"kod": 13, "aciklama": "a"}), json!({"kod": 16, "plaka": "35abc12"})]).unwrap();
        assert_eq!((l.len(), toplam, l[1]["plaka"].clone(), l[1]["id"].clone()), (2, 12.5, json!("35ABC12"), json!(1)));
        assert!(sepet_kur(&turler, "2", &[json!({"kod": 3})]).is_err(), "grup dışı");
        assert!(sepet_kur(&turler, "0", &[json!({"kod": 3}), json!({"kod": 3})]).is_err(), "posta çeki bir kez");
        assert!(sepet_kur(&turler, "2", &[json!({"kod": 99})]).is_err(), "listede yok");
        let p = istek_coz(&json!({"talep": {"bag": 4, "grup": "2", "satirlar": [{"kod": 13}], "onizleme": true}, "odeme_listesi": true})).unwrap();
        assert!(p.var() && p.odeme_listesi && p.talep.as_ref().unwrap().onizleme);
        assert!(istek_coz(&json!({"talep": {"bag": 4, "grup": "9", "satirlar": [{"kod": 13}]}})).is_err());
        assert!(istek_coz(&json!({"odeme": {"kayitlar": [], "tutar": 10}})).is_err());
        assert!(!istek_coz(&json!({})).unwrap().var());
    }

    #[test]
    fn odeme_listesi_ve_odeme() {
        use crate::icra_guncelle::{Kapsam, Mod, SahteUyap};
        let liste = json!([{"kayitID": 11, "aciklama": "AHMET YILMAZ", "yatirilanToplamMiktar": 100.5, "hmTahsilatTarih": 1764590000000_i64,
                            "tahsilatSatirDVOList": [{"harcMasrafAdi": "Tebligat Gideri", "adet": 1, "yatirilanMiktar": 100.5, "harcmiMasrafmi": "M"}]},
                           {"kayitID": 12, "aciklama": "AHMET YILMAZ", "yatirilanToplamMiktar": 20}]);
        let oz = odeme_ozeti(&liste);
        assert_eq!((oz.len(), oz[0]["kayit"].clone(), oz[0]["kalemler"][0]["tur"].clone()), (2, json!(11), json!("Masraf")));
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let calis = |ist: OdemeIstegi| {
            let l2 = liste.clone();
            let u = SahteUyap::yeni(Box::new(move |uc: &str, _g: &Value| {
                Ok(Some(match uc {
                    ODEME_LISTESI => l2.clone(),
                    ODEME_MAHKEME => json!({"type": "success", "message": "Ödeme yapıldı."}),
                    _ => Value::Null,
                }))
            }));
            let t = Tarama::new(Mod::Dosya, Kapsam::default());
            let mut uid = "U1".to_string();
            let r = rt.block_on(ode(&t, &u, 1, &mut uid, "2025/1", &ist)).unwrap();
            let c = u.cagrilar.lock().unwrap().clone();
            (r, c)
        };
        // Doğru tutar: liste + TEK atımlık ödeme (e-barobirlik, kimlikler virgüllü).
        let (r, c) = calis(OdemeIstegi { kayitlar: vec![11, 12], tutar: 120.5 });
        assert!(matches!(r.0, Sonuc::Gonderildi(_)), "{r:?}");
        let adlar: Vec<String> = c.iter().map(|x| x.0.clone()).collect();
        assert_eq!(adlar, vec![ODEME_LISTESI.to_string(), format!("TEK {ODEME_MAHKEME}")]);
        let g = &c[1].1;
        assert_eq!((g["tahsilatList"].as_str(), g["odemeTipi"].as_str(), g["dosyaId"].as_str(), g["uyapId"].clone()), (Some("11,12"), Some("7"), Some("U1"), Value::Null));
        // Tutar değişmişse ödenmez.
        let (r, c) = calis(OdemeIstegi { kayitlar: vec![11], tutar: 99.0 });
        assert!(matches!(&r.0, Sonuc::Engel(m) if m.contains("tutar değişti")) && c.len() == 1, "{r:?}");
        // Listede olmayan kalem: ödenmez.
        let (r, c) = calis(OdemeIstegi { kayitlar: vec![11, 13], tutar: 100.5 });
        assert!(matches!(r.0, Sonuc::Engel(_)) && c.len() == 1);
    }
}
