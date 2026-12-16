//! Dava dosya listesi UYAP'tan (13.12.2026; kullanıcı: "icradaki gibi dosya listesi çekecek bir buton yok dava takip
//! süreçlerinde"). Plan: docs/claude-notlar/planlar/dava-takip.md "Dava dosya listesi".
//!
//! Akış (gerekceli_karar.rs'nin hukukta çalışan istekleri, bütün dava yargı türlerine genişletildi):
//!   0. Seçilen her yargı türünün mahkeme türleri alınır (yargı türü başına 1 istek); istek sayısı ve süre tahmini
//!      gösterilir, kullanıcı onaylayınca 2. adım başlar (DESIGN.md: UYAP'a gitmeden önce tahmin).
//!   1. Her yargı türü için `yargiBirimleriSorgula_brd.ajx {yargiTuru}` → mahkeme türleri (`tablo` kodu).
//!   2. Her tür ve durum (Açık / Kapalı) için `search_phrase_detayli.ajx` sayfa sayfa → dosyalar. Künye büroya yazılır
//!      (`icra_veri::dosya_kunyesi_kaydet`, yargı türüyle). Aynı mahkeme + esas no'lu elle kayıt (`elle-…`) UYAP kaydına
//!      birleştirilir: duruşma, süre, karar, öneri, iş, not ve belgeler taşınır.
//!   3. İsteğe bağlı: tarafı olmayan dosyaların tarafları (`dosya_taraf_bilgileri_brd.ajx`, dosya başına 1 istek).
//! İstekler `evrak_toplu::_uyap` kapısından (sıra kilidi, sabit hız, doğrulamayı kullanıcı çözer, iptal).
//! CBS, ceza, idari ve arabuluculukta bu istekler canlıda denenmedi: yanıt okunamazsa uyarı yazılır, iş sürer.
//!
//!   GET  /__uyap_agent__/dava_liste                 → {tarama|null}
//!   POST /__uyap_agent__/dava_liste {yargilar, durumlar} → {tarama}   (mahkeme türleri; durum "onay")
//!   POST /__uyap_agent__/dava_liste/<id>/devam      → {tarama}   (dosya listesi)
//!   POST /__uyap_agent__/dava_liste/<id>/taraflar   → {tarama}   (liste bittikten sonra)
//!   POST /__uyap_agent__/dava_liste/<id>/iptal      → {tarama}
//!   POST /__uyap_agent__/dava_liste/<id>/captcha {token|null} → {tarama}

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use once_cell::sync::Lazy;
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::evrak_toplu::{self, Indirme, BITTI, CALISIYOR, CAPTCHA, HATA, IPTAL, KAPSAM_TUM, SIRADA};

pub const ON_EK: &str = "/__uyap_agent__/dava_liste";
const ISTEK_ARASI_SN: f64 = 4.0;
const YAVAS_EN_COK_SN: f64 = 20.0;
const MOLA_HER: usize = 25;
const MOLA_SN: u64 = 45;
const BIRIM_TURLERI: &str = "yargiBirimleriSorgula_brd.ajx";
const ARAMA: &str = "search_phrase_detayli.ajx";
const TARAF_BILGILERI: &str = "dosya_taraf_bilgileri_brd.ajx";
const SAYFA_BOYU: usize = 500;
const SAYFA_EN_COK: usize = 40;
/// Liste bitti, taraflar için kullanıcı bekleniyor.
pub const SECIM: &str = "secim";
/// Mahkeme türleri alındı, dosya listesi için kullanıcı onayı bekleniyor.
pub const ONAY: &str = "onay";
const IPTAL_HATASI: &str = "__IPTAL__";
const AG_ONEKI: &str = "AG_HATASI:";
const DURUMLAR: &[(i64, &str)] = &[(0, "Açık"), (1, "Kapalı")];

fn now_secs() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

fn metin(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn hata_var(v: &Option<Value>) -> Option<String> {
    let o = v.as_ref()?.as_object()?;
    ["error", "errorCode"].iter().map(|k| metin(o.get(*k))).find(|s| !s.is_empty())
}

#[derive(Debug, Default)]
pub struct Inner {
    pub asama: String,
    pub yargilar: Vec<i16>,
    pub durumlar: Vec<i64>,
    pub bulunan: usize,
    pub yeni: usize,
    pub birlesen: usize,
    /// Tarafı olmayan dosyalar: (büro kimliği, UYAP dosya kimliği).
    pub taraf_adaylari: Vec<(i64, String)>,
    /// Çok avukatlı oturum: taraf adayının UYAP dosya kimliği hangi avukatın oturumunda alındı (taraflar da o
    /// oturumdan sorulur; UYAP dosyaId'si oturuma bağlı olabilir).
    pub taraf_avukati: HashMap<i64, Option<String>>,
    pub i: usize,
    pub toplam: usize,
    pub taraf_alinan: usize,
    pub uyarilar: Vec<String>,
    pub mola_bitis: Option<f64>,
    /// Yargı türü → bulunan dosya sayısı.
    pub sayilar: Vec<(i16, usize)>,
    /// Yargı türü → mahkeme türleri (tablo kodu, ad); 0. adımda dolar.
    pub turler: Vec<(i16, Vec<(String, String)>)>,
}

pub struct Tarama {
    pub ind: Arc<Indirme>,
    pub inner: StdMutex<Inner>,
}

impl Tarama {
    fn new(yargilar: Vec<i16>, durumlar: Vec<i64>) -> Arc<Self> {
        let ind = Indirme::new(String::new(), "Dava dosya listesi".into(), evrak_toplu::CIKTI_TEK.into(), KAPSAM_TUM.into(), None);
        {
            let mut g = ind.inner.lock().unwrap();
            g.istek_arasi_sn = ISTEK_ARASI_SN;
            g.yavas_en_cok_sn = YAVAS_EN_COK_SN;
            g.oynama_sn = 1.0;
            g.mesaj = "Sırada…".into();
        }
        Arc::new(Self { ind, inner: StdMutex::new(Inner { asama: "tur".into(), yargilar, durumlar, ..Default::default() }) })
    }
    pub fn id(&self) -> String {
        self.ind.inner.lock().unwrap().id.clone()
    }
    fn durum(&self) -> String {
        self.ind.inner.lock().unwrap().durum.clone()
    }
    fn mesaj_yaz(&self, m: String) {
        self.ind.inner.lock().unwrap().mesaj = m;
    }
    fn durum_mesaj(&self, durum: &str, m: String) {
        let mut g = self.ind.inner.lock().unwrap();
        g.durum = durum.into();
        g.mesaj = m;
    }
    fn uyari(&self, u: String) {
        self.inner.lock().unwrap().uyarilar.push(u);
    }
    pub fn sozluk(&self) -> Value {
        let (id, durum, mesaj, captcha) = {
            let g = self.ind.inner.lock().unwrap();
            (g.id.clone(), g.durum.clone(), g.mesaj.clone(), g.captcha.clone())
        };
        let aralik = self.ind.aralik();
        let g = self.inner.lock().unwrap();
        let adlar: HashMap<i16, &str> = crate::dava_veri::DAVA_YARGI_TURLERI.iter().copied().collect();
        json!({
            "id": id, "durum": durum, "mesaj": mesaj, "captcha": captcha, "asama": g.asama,
            "bulunan": g.bulunan, "yeni": g.yeni, "birlesen": g.birlesen,
            "taraf_aday": g.taraf_adaylari.len(), "taraf_alinan": g.taraf_alinan, "i": g.i, "toplam": g.toplam,
            "taraf_sure_sn": (g.taraf_adaylari.len() as f64 * aralik) as i64,
            "tahmin_istek": tahmin_istek(&g),
            "tahmin_sn": (tahmin_istek(&g) as f64 * aralik) as i64,
            "turler": g.turler.iter().map(|(y, l)| json!({"yargi": adlar.get(y).copied().unwrap_or(""), "adet": l.len()})).collect::<Vec<_>>(),
            "sayilar": g.sayilar.iter().map(|(y, n)| json!({"yargi": adlar.get(y).copied().unwrap_or(""), "adet": n})).collect::<Vec<_>>(),
            "mola_kalan_sn": g.mola_bitis.map(|b| (b - now_secs()).max(0.0) as i64),
            "uyarilar": g.uyarilar.iter().rev().take(20).rev().collect::<Vec<_>>(),
        })
    }
}

/// Dosya listesi için en az istek: her mahkeme türü × her durum bir sayfa (500'den çok dosyalı türde fazlası).
fn tahmin_istek(g: &Inner) -> usize {
    g.turler.iter().map(|(_, l)| l.len()).sum::<usize>() * g.durumlar.len()
}

static KAYIT: Lazy<StdMutex<Option<Arc<Tarama>>>> = Lazy::new(|| StdMutex::new(None));

async fn uyap(t: &Tarama, path: &str, govde: &Value) -> Result<Option<Value>, String> {
    let (_, _, _, veri) = evrak_toplu::_uyap(&t.ind, "POST", path, Some(govde), None).await?;
    Ok(veri)
}

async fn vt<R: Send + 'static>(f: impl FnOnce(&mut postgres::Client) -> Result<R, String> + Send + 'static) -> Result<R, String> {
    crate::icra_guncelle::vt(f).await
}

async fn mola(t: &Tarama) -> Result<(), String> {
    t.inner.lock().unwrap().mola_bitis = Some(now_secs() + MOLA_SN as f64);
    for _ in 0..MOLA_SN {
        if let Err(e) = t.ind.iptal_kontrol() {
            t.inner.lock().unwrap().mola_bitis = None;
            return Err(e);
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    t.inner.lock().unwrap().mola_bitis = None;
    Ok(())
}

/// Mahkeme türleri yanıtı → (tablo kodu, ad).
pub fn turleri_ayikla(veri: &Option<Value>) -> Vec<(String, String)> {
    veri.as_ref()
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|b| {
                    let tablo = metin(b.get("tablo"));
                    if tablo.is_empty() {
                        return None;
                    }
                    let ad = metin(b.get("kod"));
                    Some((tablo.clone(), if ad.is_empty() { tablo } else { ad }))
                })
                .collect()
        })
        .unwrap_or_default()
}

// ── Veritabanı ──────────────────────────────────────────────────────────────────────────────────

/// UYAP kaydını büroya yazar; aynı mahkeme + esas no'lu elle kaydı birleştirir. Döner: (büro kimliği, yeni mi,
/// birleşen elle kayıt sayısı, tarafı yok mu).
pub fn kaydet<C: GenericClient>(c: &mut C, rec: &Value, yargi: i16) -> Result<(i64, bool, usize, bool), String> {
    let (id, yeni) = crate::icra_veri::dosya_kunyesi_kaydet(c, rec, Some(yargi))?;
    let birlesen = elle_birlestir(c, id)?;
    let tarafsiz: bool = c
        .query_one("SELECT NOT EXISTS (SELECT 1 FROM dosya_taraf WHERE dosya_id = $1 AND uyapta_gorulmedi IS NULL)", &[&id])
        .map_err(|e| e.to_string())?
        .get(0);
    Ok((id, yeni, birlesen, tarafsiz))
}

/// UYAP'tan gelen dosyayla aynı mahkeme (ad anahtarı), yargı türü ve esas no'lu elle kayıtları (`birim_id` `elle-…`)
/// bu kayda taşır ve siler. Döner: birleşen kayıt sayısı.
pub fn elle_birlestir<C: GenericClient>(c: &mut C, id: i64) -> Result<usize, String> {
    let h = |e: postgres::Error| e.to_string();
    let Some(u) = c
        .query_opt(
            "SELECT b.ad, d.yargi_turu, d.yil, d.sira_no, b.birim_id LIKE 'elle-%' FROM dosya d JOIN birim b ON b.id = d.birim_id WHERE d.id = $1",
            &[&id],
        )
        .map_err(h)?
    else {
        return Ok(0);
    };
    if u.get::<_, bool>(4) {
        return Ok(0);
    }
    let anahtar = crate::gunluk_rapor::daire_anahtari(&u.get::<_, String>(0));
    let adaylar: Vec<i64> = c
        .query(
            "SELECT d.id, b.ad FROM dosya d JOIN birim b ON b.id = d.birim_id
              WHERE b.birim_id LIKE 'elle-%' AND d.yargi_turu = $1 AND d.yil = $2 AND d.sira_no = $3 AND d.id <> $4",
            &[&u.get::<_, i16>(1), &u.get::<_, i32>(2), &u.get::<_, i32>(3), &id],
        )
        .map_err(h)?
        .iter()
        .filter(|r| crate::gunluk_rapor::daire_anahtari(&r.get::<_, String>(1)) == anahtar)
        .map(|r| r.get(0))
        .collect();
    for e in &adaylar {
        let mut tx = c.transaction().map_err(h)?;
        for tablo in ["durusma", "dava_sure", "dava_karar", "is_oneri", "gorev", "tekrar_kurali", "belge", "iletisim_notu", "gunluk_is_kaydi"] {
            tx.execute(&format!("UPDATE {tablo} SET dosya_id = $1 WHERE dosya_id = $2"), &[&id, e]).map_err(h)?;
        }
        for tablo in ["hukuk_dava_detay", "ceza_dava_detay", "idari_yargi_detay"] {
            tx.execute(
                &format!("UPDATE {tablo} SET dosya_id = $1 WHERE dosya_id = $2 AND NOT EXISTS (SELECT 1 FROM {tablo} WHERE dosya_id = $1)"),
                &[&id, e],
            )
            .map_err(h)?;
        }
        tx.execute(
            "UPDATE dosya SET sorumlu_id = COALESCE(dosya.sorumlu_id, e.sorumlu_id) FROM dosya e WHERE dosya.id = $1 AND e.id = $2",
            &[&id, e],
        )
        .map_err(h)?;
        tx.execute("DELETE FROM dosya WHERE id = $1", &[e]).map_err(h)?;
        tx.commit().map_err(h)?;
    }
    Ok(adaylar.len())
}

// ── İşler ───────────────────────────────────────────────────────────────────────────────────────

async fn turleri_al(t: &Tarama) -> Result<(), String> {
    let yargilar = t.inner.lock().unwrap().yargilar.clone();
    let adlar: HashMap<i16, &str> = crate::dava_veri::DAVA_YARGI_TURLERI.iter().copied().collect();
    for y in yargilar {
        let yad = adlar.get(&y).copied().unwrap_or("");
        t.ind.iptal_kontrol()?;
        t.mesaj_yaz(format!("{yad}: mahkeme türleri alınıyor…"));
        let veri = uyap(t, BIRIM_TURLERI, &json!({"yargiTuru": y.to_string()})).await?;
        let turler = turleri_ayikla(&veri);
        if turler.is_empty() {
            t.uyari(format!("{yad}: UYAP mahkeme türü listesi vermedi ({}).", hata_var(&veri).unwrap_or_else(|| "boş yanıt".into())));
            continue;
        }
        t.inner.lock().unwrap().turler.push((y, turler));
    }
    Ok(())
}

async fn listele(t: &Tarama) -> Result<(), String> {
    let (hepsi, durumlar) = {
        let mut g = t.inner.lock().unwrap();
        g.asama = "liste".into();
        (g.turler.clone(), g.durumlar.clone())
    };
    let adlar: HashMap<i16, &str> = crate::dava_veri::DAVA_YARGI_TURLERI.iter().copied().collect();
    // Çok avukatlı oturum (aşama 6, 14.12.2026): liste her avukatın oturumuyla ayrı alınır (UYAP her avukata yalnız
    // kendi dosyalarını verir); bulunan dosya o avukata bağlanır (dosya_avukat). Tek avukatta eskisi gibi tek tur.
    // Mahkeme türü listesi avukattan bağımsız, varsayılan oturumla bir kez alınır.
    let oturumlar: Vec<Option<String>> = if crate::avukat_veri::coklu_mu() {
        crate::uyap_proxy::avukat_oturumlari()
            .into_iter()
            .map(|(k, _)| k)
            .filter(|k| {
                let d = crate::avukat_veri::oturum_durumu(k);
                if !d.kullanilabilir() {
                    t.uyari(format!("Avukat oturumu {k} {}: bu avukatın dosyaları alınmadı.", d.etiket()));
                }
                d.kullanilabilir()
            })
            .map(Some)
            .collect()
    } else {
        vec![None]
    };
    for avukat in oturumlar {
    t.ind.avukat_ayarla(avukat.clone());
    let avukat_db = crate::icra_guncelle::avukat_db_kimligi(avukat.clone().or_else(crate::uyap_proxy::varsayilan_avukat_anahtari)).await;
    for (y, turler) in hepsi.clone() {
        let yad = adlar.get(&y).copied().unwrap_or("");
        let mut adet = 0usize;
        for (n, (kod, tad)) in turler.iter().enumerate() {
            for &durum in &durumlar {
                let dad = DURUMLAR.iter().find(|x| x.0 == durum).map_or("", |x| x.1);
                for sayfa in 1..=SAYFA_EN_COK {
                    t.ind.iptal_kontrol()?;
                    t.mesaj_yaz(format!("{yad}: {tad} ({dad}) — {}/{} tür · {} dosya bulundu", n + 1, turler.len(), t.inner.lock().unwrap().bulunan));
                    let govde = json!({"dosyaDurumKod": durum, "pageSize": SAYFA_BOYU, "pageNumber": sayfa, "birimTuru2": kod, "birimTuru3": y.to_string()});
                    let veri = uyap(t, ARAMA, &govde).await?;
                    if let Some(h) = hata_var(&veri) {
                        t.uyari(format!("{yad} / {tad} ({dad}): {h}"));
                        break;
                    }
                    let kayitlar = veri.as_ref().map(crate::gerekceli_karar::kayitlar_listesi).unwrap_or_default();
                    let n_sayfa = kayitlar.len();
                    for rec in kayitlar {
                        let etiket = format!("{} {}", metin(rec.get("birimAdi")), metin(rec.get("dosyaNo")));
                        let uyap_id = metin(rec.get("dosyaId"));
                        match vt(move |c| {
                            let r = kaydet(c, &rec, y)?;
                            if let Some(a) = avukat_db {
                                if let Err(e) = crate::avukat_veri::dosya_avukat_bagla(c, r.0, a) {
                                    println!("[!] Dava dosyası avukata bağlanamadı (dosya {}, avukat {a}): {e}", r.0);
                                }
                            }
                            Ok(r)
                        })
                        .await
                        {
                            Ok((id, yeni, birlesen, tarafsiz)) => {
                                adet += 1;
                                let mut g = t.inner.lock().unwrap();
                                g.bulunan += 1;
                                g.yeni += usize::from(yeni);
                                g.birlesen += birlesen;
                                if tarafsiz && !uyap_id.is_empty() && !g.taraf_adaylari.iter().any(|x| x.0 == id) {
                                    g.taraf_adaylari.push((id, uyap_id));
                                    g.taraf_avukati.insert(id, avukat.clone());
                                }
                            }
                            Err(e) => t.uyari(format!("{etiket}: kaydedilemedi ({e})")),
                        }
                    }
                    if n_sayfa < SAYFA_BOYU {
                        break;
                    }
                }
            }
        }
        {
            // Çok avukatta aynı yargı türü her avukat için bir kez sayılır: toplanır.
            let mut g = t.inner.lock().unwrap();
            match g.sayilar.iter_mut().find(|x| x.0 == y) {
                Some(x) => x.1 += adet,
                None => g.sayilar.push((y, adet)),
            }
        }
    }
    }
    t.ind.avukat_ayarla(None);
    Ok(())
}

async fn taraflari_al(t: &Tarama) -> Result<(), String> {
    let adaylar = t.inner.lock().unwrap().taraf_adaylari.clone();
    {
        let mut g = t.inner.lock().unwrap();
        g.asama = "taraf".into();
        g.toplam = adaylar.len();
        g.i = 0;
    }
    for (sira, (id, uyap_id)) in adaylar.into_iter().enumerate() {
        if sira > 0 && sira % MOLA_HER == 0 {
            mola(t).await?;
        }
        t.ind.iptal_kontrol()?;
        t.mesaj_yaz(format!("Taraflar alınıyor: {}/{}", sira + 1, t.inner.lock().unwrap().toplam));
        let avukat = t.inner.lock().unwrap().taraf_avukati.get(&id).cloned().flatten();
        t.ind.avukat_ayarla(avukat);
        let veri = uyap(t, TARAF_BILGILERI, &json!({"dosyaId": uyap_id})).await?;
        match veri.as_ref().and_then(Value::as_array).cloned() {
            Some(liste) => {
                vt(move |c| crate::icra_kayit::dosya_taraf_kaydet(c, id, &liste, &|_: &str| {}).map(|_| ())).await?;
                t.inner.lock().unwrap().taraf_alinan += 1;
            }
            None => t.uyari(format!("Dosya {id}: taraflar okunamadı ({}).", hata_var(&veri).unwrap_or_else(|| "beklenmeyen yanıt".into()))),
        }
        let mut g = t.inner.lock().unwrap();
        g.i = sira + 1;
        g.taraf_adaylari.retain(|x| x.0 != id);
        g.taraf_avukati.remove(&id);
    }
    t.ind.avukat_ayarla(None);
    Ok(())
}

enum Is {
    Tur,
    Liste,
    Taraf,
}

async fn calistir(t: Arc<Tarama>, is_: Is) {
    let sonuc = {
        let _sira = evrak_toplu::sira_kilidi().lock().await;
        match t.ind.iptal_kontrol() {
            Err(e) => Err(e),
            Ok(()) => {
                t.ind.inner.lock().unwrap().durum = CALISIYOR.into();
                match is_ {
                    Is::Tur => turleri_al(&t).await,
                    Is::Liste => listele(&t).await,
                    Is::Taraf => taraflari_al(&t).await,
                }
            }
        }
    };
    t.ind.inner.lock().unwrap().captcha = None;
    t.inner.lock().unwrap().mola_bitis = None;
    let (asama, bulunan, yeni, birlesen, aday, alinan, tahmin, tur_sayisi) = {
        let g = t.inner.lock().unwrap();
        (g.asama.clone(), g.bulunan, g.yeni, g.birlesen, g.taraf_adaylari.len(), g.taraf_alinan, tahmin_istek(&g), g.turler.len())
    };
    let ozet = format!(
        "{bulunan} dava dosyası UYAP'tan alındı ({yeni} yeni{}).",
        if birlesen > 0 { format!(", {birlesen} elle kayıt UYAP kaydıyla birleşti") } else { String::new() }
    );
    match sonuc {
        Err(e) if e == IPTAL_HATASI => t.durum_mesaj(IPTAL, format!("Durduruldu. {ozet}")),
        Err(e) => {
            let m = e.strip_prefix(AG_ONEKI).map(|a| format!("UYAP bağlantısı tekrar tekrar koptu ({a}).")).unwrap_or(format!("Hata: {e}"));
            t.durum_mesaj(HATA, format!("{m} {ozet}"));
        }
        Ok(()) if asama == "tur" && tur_sayisi == 0 => t.durum_mesaj(HATA, "UYAP seçilen yargı türlerinde mahkeme türü listesi vermedi; dosya aranamadı.".into()),
        Ok(()) if asama == "tur" => {
            let dk = ((tahmin as f64 * t.ind.aralik()) / 60.0).ceil().max(1.0) as i64;
            t.durum_mesaj(ONAY, format!("Mahkeme türleri alındı. Dosya listesi için en az {tahmin} istek gidecek (≈ {dk} dk; 500'den çok dosyalı türde biraz daha)."));
        }
        Ok(()) if asama == "liste" && aday > 0 => {
            t.durum_mesaj(SECIM, format!("{ozet} {aday} dosyanın tarafları yok: \"Tarafları al\" ile alınabilir (dosya başına 1 istek)."));
        }
        Ok(()) if asama == "liste" => t.durum_mesaj(BITTI, ozet),
        Ok(()) => t.durum_mesaj(BITTI, format!("{ozet} {alinan} dosyanın tarafları alındı.")),
    }
    let mut g = t.ind.inner.lock().unwrap();
    if g.durum != SECIM && g.durum != ONAY {
        g.bitis = Some(now_secs());
    }
}

fn suren(t: &Tarama) -> bool {
    [SIRADA, CALISIYOR, CAPTCHA].contains(&t.durum().as_str())
}

pub fn baslat(g: &Value) -> Result<Arc<Tarama>, String> {
    if let Some(t) = KAYIT.lock().unwrap().as_ref().filter(|t| suren(t)) {
        return Ok(t.clone());
    }
    let gecerli: Vec<i16> = crate::dava_veri::DAVA_YARGI_TURLERI.iter().map(|x| x.0).collect();
    let mut yargilar: Vec<i16> = g["yargilar"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_i64()).filter_map(|x| i16::try_from(x).ok()).filter(|x| gecerli.contains(x)).collect())
        .unwrap_or_default();
    yargilar.dedup();
    if yargilar.is_empty() {
        return Err("En az bir yargı türü seçin.".into());
    }
    let mut durumlar: Vec<i64> = g["durumlar"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_i64()).filter(|x| DURUMLAR.iter().any(|d| d.0 == *x)).collect())
        .unwrap_or_else(|| vec![0]);
    durumlar.sort();
    durumlar.dedup();
    if durumlar.is_empty() {
        return Err("Açık ya da kapalı dosyalardan en az birini seçin.".into());
    }
    let t = Tarama::new(yargilar, durumlar);
    *KAYIT.lock().unwrap() = Some(t.clone());
    tokio::spawn(calistir(t.clone(), Is::Tur));
    Ok(t)
}

/// Bekleyen bir adımı (onay → liste, seçim → taraflar) sürdürür.
fn surdur(t: &Arc<Tarama>, bekle: &str, is_: Is, mesaj: &str) -> Result<(), String> {
    if t.durum() != bekle {
        return Err("Bu adım şu anda başlatılamaz (iş sürüyor ya da bitti).".into());
    }
    {
        let mut g = t.ind.inner.lock().unwrap();
        g.durum = SIRADA.into();
        g.iptal = false;
        g.mesaj = mesaj.into();
    }
    tokio::spawn(calistir(t.clone(), is_));
    Ok(())
}

fn json_resp(status: u16, val: Value) -> (u16, HashMap<String, String>, Vec<u8>) {
    let mut h = HashMap::new();
    h.insert("content-type".to_string(), "application/json; charset=utf-8".to_string());
    (status, h, serde_json::to_vec(&val).unwrap_or_else(|_| b"{}".to_vec()))
}

pub async fn handle_http(method: &str, path: &str, body: &[u8]) -> (u16, HashMap<String, String>, Vec<u8>) {
    let rest = path.trim_start_matches('/').strip_prefix(ON_EK.trim_start_matches('/')).unwrap_or("").trim_matches('/');
    let parts: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
    let govde: Value = if method == "POST" && !body.is_empty() {
        match serde_json::from_slice::<Value>(body) {
            Ok(v) => v,
            Err(_) => return json_resp(400, json!({"error": "Geçersiz JSON gövdesi."})),
        }
    } else {
        Value::Null
    };
    let aktif = KAYIT.lock().unwrap().clone();
    if parts.is_empty() {
        return match method {
            "GET" => json_resp(200, json!({"tarama": aktif.map(|t| t.sozluk())})),
            "POST" => match baslat(&govde) {
                Ok(t) => json_resp(201, json!({"tarama": t.sozluk()})),
                Err(e) => json_resp(400, json!({"error": e})),
            },
            _ => json_resp(405, json!({"error": "Yöntem desteklenmiyor."})),
        };
    }
    let Some(t) = aktif.filter(|t| t.id() == parts[0]) else {
        return json_resp(404, json!({"error": "İş bulunamadı."}));
    };
    match (parts.get(1).copied().unwrap_or(""), method) {
        ("", "GET") => json_resp(200, json!({"tarama": t.sozluk()})),
        ("devam", "POST") => match surdur(&t, ONAY, Is::Liste, "Dosya listesi sırada…") {
            Ok(()) => json_resp(200, json!({"tarama": t.sozluk()})),
            Err(e) => json_resp(400, json!({"error": e})),
        },
        ("taraflar", "POST") => match surdur(&t, SECIM, Is::Taraf, "Taraflar sırada…") {
            Ok(()) => json_resp(200, json!({"tarama": t.sozluk()})),
            Err(e) => json_resp(400, json!({"error": e})),
        },
        ("iptal", "POST") => {
            if [SECIM, ONAY].contains(&t.durum().as_str()) {
                let m = if t.durum() == ONAY { "Vazgeçildi; dosya listesi alınmadı." } else { "Taraflar alınmadı." };
                t.durum_mesaj(IPTAL, m.into());
                t.ind.inner.lock().unwrap().bitis = Some(now_secs());
            } else {
                t.ind.iptal_et();
            }
            json_resp(200, json!({"tarama": t.sozluk()}))
        }
        ("captcha", "POST") => {
            let jeton = govde.get("token").and_then(Value::as_str).filter(|j| j.len() < 8192).unwrap_or("");
            if t.durum() == CAPTCHA {
                t.ind.captcha_coz(jeton);
            }
            json_resp(200, json!({"tarama": t.sozluk()}))
        }
        _ => json_resp(405, json!({"error": "Yöntem/eylem desteklenmiyor."})),
    }
}

// ── Testler ─────────────────────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mahkeme_turleri_ayiklanir() {
        let v = Some(json!([{"tablo": "0991", "kod": "Asliye Hukuk Mahkemesi"}, {"tablo": "", "kod": "x"}, {"tablo": "0992"}]));
        assert_eq!(turleri_ayikla(&v), vec![("0991".to_string(), "Asliye Hukuk Mahkemesi".to_string()), ("0992".to_string(), "0992".to_string())]);
        assert!(turleri_ayikla(&Some(json!({"error": "yetki yok"}))).is_empty());
        assert_eq!(hata_var(&Some(json!({"errorCode": "E1"}))), Some("E1".into()));
    }
}

/// Gerçek veritabanında: UYAP kaydı yazılır, aynı mahkeme + esas no'lu elle kayıt birleşir (duruşması taşınır).
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    let elle = json!({"birimId": "elle-listedeneme", "birimAdi": "Liste Denemesi 4. Asliye Hukuk Mahkemesi", "dosyaNo": "2026/451",
                      "dosyaTurKod": 15, "dosyaTur": "Hukuk Dava Dosyası", "dosyaDurumKod": 0, "dosyaDurum": "Açık"});
    let (e, _) = crate::icra_veri::dosya_kunyesi_kaydet(c, &elle, Some(1)).unwrap();
    c.execute("INSERT INTO durusma (dosya_id, tarih, tur, kaynak) VALUES ($1, CURRENT_DATE + 3, 'durusma', 'elle')", &[&e]).unwrap();
    let rec = json!({"dosyaId": "uyap-liste-451", "birimId": "9451", "birimAdi": "Liste Denemesi 4. Asliye Hukuk Mahkemesi", "dosyaNo": "2026/451",
                     "dosyaTurKod": 15, "dosyaTur": "Hukuk Dava Dosyası", "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaAcilisTarihi": "02.03.2026"});
    let (id, yeni, birlesen, tarafsiz) = kaydet(c, &rec, 1).unwrap();
    assert!(yeni && tarafsiz);
    assert_eq!(birlesen, 1);
    assert!(c.query_opt("SELECT 1 FROM dosya WHERE id = $1", &[&e]).unwrap().is_none(), "elle kayıt silindi");
    let n: i64 = c.query_one("SELECT count(*) FROM durusma WHERE dosya_id = $1", &[&id]).unwrap().get(0);
    assert_eq!(n, 1, "duruşma UYAP kaydına taşındı");
    // İkinci okuma yeni sayılmaz, birleştirecek bir şey yok.
    assert_eq!(kaydet(c, &rec, 1).unwrap().1, false);
}
