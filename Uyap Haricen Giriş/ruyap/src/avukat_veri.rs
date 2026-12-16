//! Çok avukatlı oturum: avukat kayıtları, dosya ↔ avukat bağları, çalışan yetkileri ve imzalayan çözümü
//! (şema 0054; plan: `docs/claude-notlar/planlar/coklu-avukat-oturumu.md`, 13.12.2026).
//!
//! PIN burada hiç yok: yalnız bellekte (`uyap_proxy::GatewaySession`).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use postgres::GenericClient;
use serde::Serialize;
use serde_json::{json, Value};

use crate::uyap_giris_disaridan::GirisKimligi;

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// `avukat` satırı.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Avukat {
    pub id: i64,
    pub uyap_avukat_id: String,
    pub ad: String,
    pub tckn: Option<String>,
    pub baro_sicil: String,
    pub sertifika_seri: Option<String>,
    pub sertifika_id: Option<String>,
    pub renk: String,
    pub aktif: bool,
}

const AVUKAT_SUTUNLARI: &str =
    "id, uyap_avukat_id, ad, tckn, baro_sicil, sertifika_seri, sertifika_id, renk, aktif";

fn satirdan(s: &postgres::Row) -> Avukat {
    Avukat {
        id: s.get(0),
        uyap_avukat_id: s.get(1),
        ad: s.get(2),
        tckn: s.get(3),
        baro_sicil: s.get(4),
        sertifika_seri: s.get(5),
        sertifika_id: s.get(6),
        renk: s.get(7),
        aktif: s.get(8),
    }
}

fn bos_degil(s: &str) -> Option<&str> {
    let t = s.trim();
    (!t.is_empty()).then_some(t)
}

/// UYAP girişinde avukatı kaydeder (en iyi çaba): büro veritabanı bu bilgisayarda yoksa (uzak cihaz, komut satırı
/// aracı) bir şey yapmaz; hata girişi bozmaz, girişi bekletmez (arka planda). `eimza_avukatini_kaydet` ile aynı ilke.
pub fn giriste_kaydet(k: &GirisKimligi) {
    if bos_degil(&k.uyap_avukat_id).is_none() || !crate::veritabani::hazir() {
        return;
    }
    let k = k.clone();
    std::thread::spawn(move || {
        if let Err(e) = crate::veritabani::baglanti().and_then(|mut b| avukat_kaydet(&mut *b, &k)) {
            println!("[!] Avukat kaydı güncellenemedi: {e}");
        }
    });
}

/// Avukatı UYAP avukat kimliğine göre ekler ya da günceller; boş gelen alan eski değeri silmez. Döner: `avukat.id`.
pub fn avukat_kaydet<C: GenericClient>(c: &mut C, k: &GirisKimligi) -> Result<i64, String> {
    let uyap_id = bos_degil(&k.uyap_avukat_id).ok_or("UYAP avukat kimliği boş")?;
    let ad = k.ad.trim();
    let tckn = k.tckn.as_deref().and_then(bos_degil);
    let seri = k.seri.as_deref().and_then(bos_degil);
    let sertifika_id = bos_degil(&k.sertifika_id);
    let satir = c
        .query_one(
            "INSERT INTO avukat (uyap_avukat_id, ad, tckn, sertifika_seri, sertifika_id, son_giris)
             VALUES ($1, $2, $3, $4, $5, now())
             ON CONFLICT (uyap_avukat_id) DO UPDATE SET
                 ad = COALESCE(NULLIF(EXCLUDED.ad, ''), avukat.ad),
                 tckn = COALESCE(EXCLUDED.tckn, avukat.tckn),
                 sertifika_seri = COALESCE(EXCLUDED.sertifika_seri, avukat.sertifika_seri),
                 sertifika_id = COALESCE(EXCLUDED.sertifika_id, avukat.sertifika_id),
                 son_giris = now()
             RETURNING id",
            &[&uyap_id, &ad, &tckn, &seri, &sertifika_id],
        )
        .map_err(hata)?;
    Ok(satir.get(0))
}

/// Bütün avukatlar (önce etkinler, ada göre).
pub fn avukatlar<C: GenericClient>(c: &mut C) -> Result<Vec<Avukat>, String> {
    let sql = format!("SELECT {AVUKAT_SUTUNLARI} FROM avukat ORDER BY aktif DESC, ad, id");
    Ok(c.query(&sql, &[]).map_err(hata)?.iter().map(satirdan).collect())
}

pub fn avukat_uyap_kimligiyle<C: GenericClient>(c: &mut C, uyap_avukat_id: &str) -> Result<Option<Avukat>, String> {
    let sql = format!("SELECT {AVUKAT_SUTUNLARI} FROM avukat WHERE uyap_avukat_id = $1");
    Ok(c.query_opt(&sql, &[&uyap_avukat_id.trim()]).map_err(hata)?.as_ref().map(satirdan))
}

/// Çalışanın iş yapabileceği avukatlar (yalnız açıkça tanımlananlar; yetki ekranı aşama 7).
pub fn kullanici_avukatlari<C: GenericClient>(c: &mut C, kullanici_id: i64) -> Result<Vec<Avukat>, String> {
    let sql = format!(
        "SELECT {} FROM avukat a JOIN kullanici_avukat ka ON ka.avukat_id = a.id
         WHERE ka.kullanici_id = $1 AND a.aktif ORDER BY a.ad, a.id",
        AVUKAT_SUTUNLARI.split(", ").map(|s| format!("a.{s}")).collect::<Vec<_>>().join(", ")
    );
    Ok(c.query(&sql, &[&kullanici_id]).map_err(hata)?.iter().map(satirdan).collect())
}

/// Çalışanın avukat yetkilerini verilen kümeyle değiştirir.
pub fn kullanici_avukatlarini_ayarla<C: GenericClient>(c: &mut C, kullanici_id: i64, avukat_idler: &[i64]) -> Result<(), String> {
    let mut tx = c.transaction().map_err(hata)?;
    tx.execute("DELETE FROM kullanici_avukat WHERE kullanici_id = $1", &[&kullanici_id]).map_err(hata)?;
    for a in avukat_idler {
        tx.execute(
            "INSERT INTO kullanici_avukat (kullanici_id, avukat_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            &[&kullanici_id, a],
        )
        .map_err(hata)?;
    }
    tx.commit().map_err(hata)
}

pub fn kullanici_yetkili_mi<C: GenericClient>(c: &mut C, kullanici_id: i64, avukat_id: i64) -> Result<bool, String> {
    Ok(c
        .query_opt(
            "SELECT 1 FROM kullanici_avukat WHERE kullanici_id = $1 AND avukat_id = $2",
            &[&kullanici_id, &avukat_id],
        )
        .map_err(hata)?
        .is_some())
}

/// Dosyayı avukata bağlar (UYAP listesinde görüldü): yoksa ekler, varsa son görülmeyi yeniler.
pub fn dosya_avukat_bagla<C: GenericClient>(c: &mut C, dosya_id: i64, avukat_id: i64) -> Result<(), String> {
    c.execute(
        "INSERT INTO dosya_avukat (dosya_id, avukat_id) VALUES ($1, $2)
         ON CONFLICT (dosya_id, avukat_id) DO UPDATE SET son_gorulme = now()",
        &[&dosya_id, &avukat_id],
    )
    .map_err(hata)?;
    Ok(())
}

/// Dosyaya bağlı etkin avukatlarımızın kimlikleri (küçükten büyüğe).
pub fn dosya_avukatlari<C: GenericClient>(c: &mut C, dosya_id: i64) -> Result<Vec<i64>, String> {
    Ok(c
        .query(
            "SELECT da.avukat_id FROM dosya_avukat da JOIN avukat a ON a.id = da.avukat_id
             WHERE da.dosya_id = $1 AND a.aktif ORDER BY da.avukat_id",
            &[&dosya_id],
        )
        .map_err(hata)?
        .iter()
        .map(|s| s.get(0))
        .collect())
}

/// Kullanıcının seçtiği imzalayanı yazar (None: seçimi kaldırır).
pub fn imzalayan_ayarla<C: GenericClient>(c: &mut C, dosya_id: i64, avukat_id: Option<i64>) -> Result<(), String> {
    c.execute("UPDATE dosya SET imzalayan_avukat_id = $2 WHERE id = $1", &[&dosya_id, &avukat_id])
        .map_err(hata)?;
    Ok(())
}

/// Dosyanın imzalayanı kim?
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "tur", content = "avukat", rename_all = "snake_case")]
pub enum Imzalayan {
    /// Bu avukat imzalar.
    Avukat(i64),
    /// Belirsiz: gönderimden önce kullanıcıya sorulmalı (adaylar; boşsa dosyada bağlı avukatımız yok).
    Sor(Vec<i64>),
}

/// İmzalayan kuralı (saf):
/// 1. Kullanıcı seçtiyse o — dosyaya bağlı avukat listesi boşsa ya da seçilen bu listedeyse.
///    Seçilen artık bağlı değilse (vekillikten çıkmış) sessizce başkasına geçilmez: sorulur.
/// 2. Seçim yoksa ve dosyada tek avukatımız vekilse o.
/// 3. Aksi halde (hiç ya da birden çok avukat) sorulur.
pub fn imzalayan_kurali(secilen: Option<i64>, bagli: &[i64]) -> Imzalayan {
    match secilen {
        Some(a) if bagli.is_empty() || bagli.contains(&a) => Imzalayan::Avukat(a),
        Some(_) => Imzalayan::Sor(bagli.to_vec()),
        None if bagli.len() == 1 => Imzalayan::Avukat(bagli[0]),
        None => Imzalayan::Sor(bagli.to_vec()),
    }
}

/// Dosyanın imzalayanını veritabanından çözer ([`imzalayan_kurali`]). Seçilen avukat etkin değilse seçilmemiş sayılır.
pub fn imzalayani_coz<C: GenericClient>(c: &mut C, dosya_id: i64) -> Result<Imzalayan, String> {
    let secilen: Option<i64> = c
        .query_opt(
            "SELECT d.imzalayan_avukat_id FROM dosya d JOIN avukat a ON a.id = d.imzalayan_avukat_id
             WHERE d.id = $1 AND a.aktif",
            &[&dosya_id],
        )
        .map_err(hata)?
        .and_then(|s| s.get(0));
    let bagli = dosya_avukatlari(c, dosya_id)?;
    Ok(imzalayan_kurali(secilen, &bagli))
}

// ── Yetki (aşama 7, ara karar 14.12.2026) ───────────────────────────────────────────────────────

/// Büro çalışanının iş yapabileceği avukatlar.
///
/// **Ara karar (14.12.2026; kullanıcıyla kesinleştirilecek):**
/// - Yönetici her zaman bütün avukatları görür.
/// - `kullanici_avukat` tablosunda HİÇ satır yoksa (yeni kurulum / geçiş dönemi) herkes bütün avukatları görür.
/// - Tabloda en az bir satır varsa çalışan yalnız kendisine tanımlanan avukatları görür (satırı yoksa hiçbirini).
/// - Hesabı bilinmeyen istek (ofis bilgisayarının kendisi, programa henüz giriş yapılmamış) bütün avukatları görür.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct AvukatKapsami {
    pub hepsi: bool,
    /// `avukat.id`
    pub idler: Vec<i64>,
    /// Aynı avukatların UYAP avukat kimlikleri (oturum anahtarları).
    pub uyap: Vec<String>,
}

impl AvukatKapsami {
    pub fn hepsi() -> Self {
        Self { hepsi: true, ..Default::default() }
    }
    pub fn izinli(&self, avukat_id: i64) -> bool {
        self.hepsi || self.idler.contains(&avukat_id)
    }
    /// Oturum anahtarına göre. İlk girişten önceki geçici anahtarlar (`varsayilan`, `gecici-N`) veritabanında yok:
    /// yalnız bütün avukatları gören kullanabilir.
    pub fn izinli_anahtar(&self, anahtar: &str) -> bool {
        self.hepsi || self.uyap.iter().any(|u| u == anahtar.trim())
    }
}

/// Yetki kuralı (saf; bkz. [`AvukatKapsami`]). `izinliler`: çalışana tanımlı (avukat.id, UYAP avukat kimliği).
pub fn yetki_kurali(yonetici: bool, tablo_bos: bool, izinliler: Vec<(i64, String)>) -> AvukatKapsami {
    if yonetici || tablo_bos {
        return AvukatKapsami::hepsi();
    }
    let (idler, uyap) = izinliler.into_iter().unzip();
    AvukatKapsami { hepsi: false, idler, uyap }
}

/// Hesabın avukat kapsamı (veritabanından). `hesap` yoksa bu bilgisayarda girişli hesap; o da yoksa bütün avukatlar.
/// Büro kişisinin (İş Listesi / Dava Takip uçlarının `Kisi`'si) kapsamı: [`kullanici_kapsami`] ile aynı kural.
pub fn kisi_kapsami<C: GenericClient>(c: &mut C, kisi_id: i64, yonetici: bool) -> Result<AvukatKapsami, String> {
    let tablo_bos: bool = c.query_one("SELECT NOT EXISTS (SELECT 1 FROM kullanici_avukat)", &[]).map_err(hata)?.get(0);
    let izinliler = if yonetici || tablo_bos {
        Vec::new()
    } else {
        c.query(
            "SELECT a.id, a.uyap_avukat_id FROM kullanici_avukat ka JOIN avukat a ON a.id = ka.avukat_id
              WHERE ka.kullanici_id = $1 AND a.aktif ORDER BY a.id",
            &[&kisi_id],
        )
        .map_err(hata)?
        .iter()
        .map(|s| (s.get(0), s.get(1)))
        .collect()
    };
    Ok(yetki_kurali(yonetici, tablo_bos, izinliler))
}

pub fn kullanici_kapsami<C: GenericClient>(c: &mut C, hesap: Option<&str>) -> Result<AvukatKapsami, String> {
    let hesap = hesap.map(str::to_string).or_else(crate::kimlik::ofis_hesabi);
    let Some(h) = hesap.as_deref().map(str::trim).filter(|h| !h.is_empty()) else {
        return Ok(AvukatKapsami::hepsi());
    };
    let kisi = crate::is_veri::kisi_bul(c, h)?;
    let tablo_bos: bool = c.query_one("SELECT NOT EXISTS (SELECT 1 FROM kullanici_avukat)", &[]).map_err(hata)?.get(0);
    let izinliler = match &kisi {
        Some(k) if !k.yonetici && !tablo_bos => c
            .query(
                "SELECT a.id, a.uyap_avukat_id FROM kullanici_avukat ka JOIN avukat a ON a.id = ka.avukat_id
                  WHERE ka.kullanici_id = $1 AND a.aktif ORDER BY a.id",
                &[&k.id],
            )
            .map_err(hata)?
            .iter()
            .map(|s| (s.get(0), s.get(1)))
            .collect(),
        _ => Vec::new(),
    };
    Ok(yetki_kurali(kisi.is_some_and(|k| k.yonetici), tablo_bos, izinliler))
}

const KAPSAM_OMRU: Duration = Duration::from_secs(30);
static KAPSAM_ONBELLEGI: Lazy<Mutex<HashMap<String, (Instant, AvukatKapsami)>>> = Lazy::new(|| Mutex::new(HashMap::new()));

/// [`kullanici_kapsami`], 30 sn bellekte (vekil sunucu her UYAP isteğinde veritabanına gitmesin). Büro veritabanı bu
/// bilgisayarda yoksa (uzak cihaz) bütün avukatlar. Veritabanı hatasında kapalı kalır (hiçbir avukat): yetkisiz bir
/// avukatın oturumu yanlışlıkla açılmasın. Bloklar: async koddan `spawn_blocking` içinde çağrılmalı.
pub fn kapsam_onbellekli(hesap: Option<&str>) -> AvukatKapsami {
    if !crate::veritabani::hazir() {
        return AvukatKapsami::hepsi();
    }
    let anahtar = hesap.map(str::trim).unwrap_or("").to_string();
    if let Some((t, k)) = KAPSAM_ONBELLEGI.lock().get(&anahtar) {
        if t.elapsed() < KAPSAM_OMRU {
            return k.clone();
        }
    }
    let k = match crate::veritabani::baglanti().and_then(|mut b| kullanici_kapsami(&mut *b, hesap)) {
        Ok(k) => k,
        Err(e) => {
            println!("[!] Avukat yetkisi okunamadı ({anahtar}): {e}");
            return AvukatKapsami::default();
        }
    };
    let mut o = KAPSAM_ONBELLEGI.lock();
    if o.len() > 500 {
        o.clear();
    }
    o.insert(anahtar, (Instant::now(), k.clone()));
    k
}

/// Yetkiler değişince (yetki ekranı) bellekteki kapsamlar atılır.
pub fn kapsam_onbellegini_temizle() {
    KAPSAM_ONBELLEGI.lock().clear();
}

// ── Oturum durumu ───────────────────────────────────────────────────────────────────────────────

/// Avukat oturumunun durumu (tepsi "Avukatlar" listesi, arayüz çipi, yönlendirme).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OturumDurumu {
    /// Giriş yapılmış.
    Acik,
    /// Oturum var, henüz giriş yapılmamış (ilk istekte giriş yapılır).
    Kapali,
    /// Son giriş denemesi geçici hatayla bitti (kart takılı değil, e-imza istemcisi hazır değil…); 20 sn sonra yeniden denenir.
    Gecici,
    /// Bu avukat için oturum yok (PIN girilmemiş / kaldırılmış).
    Yok,
    /// Kalıcı kilit (PIN reddedildi / kimlik tutmadı): kendiliğinden yeniden denenmez.
    Kilitli,
}

impl OturumDurumu {
    /// İstek atılabilir mi (açık değilse ilk istekte giriş denenir).
    pub fn kullanilabilir(self) -> bool {
        matches!(self, OturumDurumu::Acik | OturumDurumu::Kapali | OturumDurumu::Gecici)
    }
    pub fn etiket(self) -> &'static str {
        match self {
            OturumDurumu::Acik => "açık",
            OturumDurumu::Kapali => "kapalı",
            OturumDurumu::Gecici => "kart yok / bağlanamadı",
            OturumDurumu::Yok => "oturum yok",
            OturumDurumu::Kilitli => "kilitli",
        }
    }
}

/// Oturum anahtarının (UYAP avukat kimliği) durumu.
pub fn oturum_durumu(anahtar: &str) -> OturumDurumu {
    match crate::uyap_proxy::get_gw_avukat(anahtar) {
        None => OturumDurumu::Yok,
        Some(g) if g.giris_hatasi.lock().is_some() => OturumDurumu::Kilitli,
        Some(g) if g.logged_in.load(std::sync::atomic::Ordering::SeqCst) => OturumDurumu::Acik,
        Some(g) if g.gecici_hata.lock().is_some() => OturumDurumu::Gecici,
        Some(_) => OturumDurumu::Kapali,
    }
}

/// Birden çok avukat oturumu var mı. Yoksa her iş eskisi gibi varsayılan oturumla yürür (tek avukatlı büro: davranış
/// değişmez, veritabanına da bakılmaz).
pub fn coklu_mu() -> bool {
    crate::uyap_proxy::avukat_oturumlari().len() > 1
}

/// Varsayılan oturumun avukat adı (plan kutusu: "… dosya Av. X ile").
pub fn varsayilan_ad() -> String {
    crate::uyap_proxy::get_gw()
        .and_then(|g| g.avukat_adi.lock().clone())
        .filter(|a| !a.trim().is_empty())
        .map(|a| avukat_etiketi(&a))
        .unwrap_or_else(|| "varsayılan avukat".into())
}

// ── Yönlendirme: dosya → hangi avukatın oturumu (aşama 4) ───────────────────────────────────────

/// Yönlendirme için avukat: kimlik, oturum anahtarı (UYAP avukat kimliği), ad.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvukatBilgi {
    pub id: i64,
    pub anahtar: String,
    pub ad: String,
}

/// Dosyanın isteklerinin hangi oturumdan gideceği.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "tur", rename_all = "snake_case")]
pub enum Yonlendirme {
    /// Varsayılan oturum: tek avukatlı kullanım ya da avukatı belli olmayan dosyada yalnız okuma.
    Varsayilan,
    /// Bu avukatın oturumu.
    Avukat { id: i64, anahtar: String, ad: String },
    /// İstek atılmaz (göster ama istek atma); neden kullanıcıya yazılır.
    Atla { neden: String },
}

pub fn avukat_etiketi(ad: &str) -> String {
    let ad = ad.trim();
    if ad.is_empty() { "Avukat".into() } else { format!("Av. {ad}") }
}

/// Yönlendirme kuralı (saf). `gonderim`: imzalı / yazma işi (talep, ödeme); okuma değil.
/// - İmzalayan belliyse ([`imzalayan_kurali`]) o avukat — yetkisi ve oturumu varsa; yoksa atlanır (başka avukata düşülmez).
/// - Dosyaya bağlı avukatımız yoksa (liste henüz avukatlarla alınmadı): okuma varsayılan oturumla, gönderim atlanır.
/// - Birden çok avukatımız vekilse ve seçim yoksa: gönderim atlanır ("imzalayanı seçin"); okuma, yetkili ve oturumu
///   açık ilk avukatla (herhangi bir vekil okuyabilir).
pub fn yonlendir(
    imzalayan: &Imzalayan,
    gonderim: bool,
    kapsam: &AvukatKapsami,
    avukatlar: &[AvukatBilgi],
    durum: &dyn Fn(&str) -> OturumDurumu,
) -> Yonlendirme {
    let bul = |id: i64| avukatlar.iter().find(|a| a.id == id);
    let engel = |a: &AvukatBilgi| -> Option<String> {
        let et = avukat_etiketi(&a.ad);
        if !kapsam.izinli(a.id) {
            return Some(format!("{et} ile iş yapma yetkiniz yok"));
        }
        match durum(&a.anahtar) {
            OturumDurumu::Yok => Some(format!("{et} için UYAP oturumu açık değil (Avukatlar listesinden PIN girilmeli)")),
            OturumDurumu::Kilitli => Some(format!("{et} oturumu kilitli (PIN reddedildi; yeniden başlatılmalı)")),
            _ => None,
        }
    };
    let sec = |a: &AvukatBilgi| Yonlendirme::Avukat { id: a.id, anahtar: a.anahtar.clone(), ad: a.ad.clone() };
    let atla = |neden: String| Yonlendirme::Atla { neden };
    match imzalayan {
        Imzalayan::Avukat(id) => match bul(*id) {
            None => atla("İmzalayan avukatın kaydı bulunamadı (etkin değil)".into()),
            Some(a) => engel(a).map(atla).unwrap_or_else(|| sec(a)),
        },
        Imzalayan::Sor(adaylar) if adaylar.is_empty() => {
            if gonderim {
                atla("Dosyanın avukatı belli değil: önce dosya listesini UYAP'tan alın ya da imzalayan avukatı seçin".into())
            } else {
                Yonlendirme::Varsayilan
            }
        }
        Imzalayan::Sor(adaylar) => {
            if gonderim {
                let adlar: Vec<String> = adaylar.iter().filter_map(|i| bul(*i)).map(|a| avukat_etiketi(&a.ad)).collect();
                return atla(format!("Dosyada birden çok avukatımız vekil ({}): imzalayan avukatı seçin", adlar.join(", ")));
            }
            let mut ilk_engel = None;
            for a in adaylar.iter().filter_map(|i| bul(*i)) {
                match engel(a) {
                    None => return sec(a),
                    Some(n) => {
                        ilk_engel.get_or_insert(n);
                    }
                }
            }
            atla(ilk_engel.unwrap_or_else(|| "Dosyanın avukatları etkin değil".into()))
        }
    }
}

/// Etkin avukatlar (yönlendirme için).
pub fn avukat_bilgileri<C: GenericClient>(c: &mut C) -> Result<Vec<AvukatBilgi>, String> {
    Ok(c
        .query("SELECT id, uyap_avukat_id, ad FROM avukat WHERE aktif ORDER BY id", &[])
        .map_err(hata)?
        .iter()
        .map(|s| AvukatBilgi { id: s.get(0), anahtar: s.get(1), ad: s.get(2) })
        .collect())
}

/// Dosyanın yönlendirmesi (veritabanı + bellekteki oturumlar).
pub fn dosya_yonlendir<C: GenericClient>(c: &mut C, dosya_id: i64, kapsam: &AvukatKapsami, gonderim: bool) -> Result<Yonlendirme, String> {
    let imz = imzalayani_coz(c, dosya_id)?;
    let avukatlar = avukat_bilgileri(c)?;
    Ok(yonlendir(&imz, gonderim, kapsam, &avukatlar, &oturum_durumu))
}

/// Birçok dosyanın yönlendirmesi (toplu işler): avukat listesi bir kez okunur.
pub fn dosyalari_yonlendir<C: GenericClient>(c: &mut C, dosyalar: &[i64], kapsam: &AvukatKapsami, gonderim: bool) -> Result<Vec<(i64, Yonlendirme)>, String> {
    let avukatlar = avukat_bilgileri(c)?;
    let mut out = Vec::with_capacity(dosyalar.len());
    for d in dosyalar {
        let imz = imzalayani_coz(c, *d)?;
        out.push((*d, yonlendir(&imz, gonderim, kapsam, &avukatlar, &oturum_durumu)));
    }
    Ok(out)
}

// ── Tarayıcıdan gelen istek: hangi avukatın oturumu (aşama 4–5) ─────────────────────────────────

/// Tarayıcının avukat seçimini taşıyan çerez (üst çubuktaki avukat çipi yazar).
pub const AVUKAT_CEREZI: &str = "cu_avukat";
/// Bağlı dosyanın avukatını açıkça bildiren başlık (Armonia Yazı, 121 talebi, e-imza alanı).
pub const AVUKAT_BASLIGI: &str = "x-cu-avukat";

/// Tarayıcı isteğinin avukat oturumu (saf):
/// 1. Başlık (`X-CU-Avukat`) verilmişse YALNIZ o: oturumu yoksa ya da çalışan yetkili değilse hata (imza / gönderim
///    başka avukata düşmesin).
/// 2. Çerez (`cu_avukat`) geçerliyse (oturum var, yetkili) o; geçersizse yok sayılır.
/// 3. Varsayılan avukat yetkiliyse o; değilse yetkili ilk oturum. Hiçbiri yoksa hata.
pub fn avukat_secimi(
    baslik: Option<&str>,
    cerez: Option<&str>,
    kapsam: &AvukatKapsami,
    oturumlar: &[String],
    varsayilan: Option<&str>,
) -> Result<String, String> {
    let gecerli = |k: &str| oturumlar.iter().any(|o| o == k) && kapsam.izinli_anahtar(k);
    fn temiz(s: Option<&str>) -> Option<&str> {
        s.map(str::trim).filter(|s| !s.is_empty())
    }
    if let Some(b) = temiz(baslik) {
        return if gecerli(b) {
            Ok(b.to_string())
        } else {
            Err("İstenen avukatın UYAP oturumu açık değil ya da bu avukatla iş yapma yetkiniz yok.".into())
        };
    }
    if let Some(c) = temiz(cerez).filter(|c| gecerli(c)) {
        return Ok(c.to_string());
    }
    if let Some(v) = varsayilan.filter(|v| gecerli(v)) {
        return Ok(v.to_string());
    }
    oturumlar
        .iter()
        .find(|o| kapsam.izinli_anahtar(o))
        .cloned()
        .ok_or_else(|| "Yetkili olduğunuz bir avukatın UYAP oturumu açık değil.".into())
}

/// Tarayıcı isteğinin avukatı (veritabanı + oturum listesi; bloklar). Tek avukatlı büroda Ok(None): varsayılan oturum,
/// veritabanına bakılmaz (davranış değişmez).
pub fn istek_avukati(baslik: Option<&str>, cerez: Option<&str>, hesap: Option<&str>) -> Result<Option<String>, String> {
    let oturumlar: Vec<String> = crate::uyap_proxy::avukat_oturumlari().into_iter().map(|(k, _)| k).collect();
    if oturumlar.len() <= 1 {
        // Tek oturum: açık istenen başka bir avukatsa yine de reddedilir (yanlış karta düşmesin).
        if let Some(b) = baslik.map(str::trim).filter(|b| !b.is_empty()) {
            if !oturumlar.iter().any(|o| o == b) {
                return Err("İstenen avukatın UYAP oturumu açık değil.".into());
            }
        }
        return Ok(None);
    }
    let kapsam = kapsam_onbellekli(hesap);
    let v = crate::uyap_proxy::varsayilan_avukat_anahtari();
    avukat_secimi(baslik, cerez, &kapsam, &oturumlar, v.as_deref()).map(Some)
}

// ── Toplu işlerde avukata göre gruplama ─────────────────────────────────────────────────────────

/// Aynı oturumdan gidecek dosyalar.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Grup {
    /// Oturum anahtarı; None: varsayılan oturum.
    pub anahtar: Option<String>,
    pub avukat_id: Option<i64>,
    pub ad: String,
    pub dosyalar: Vec<i64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Gruplama {
    pub gruplar: Vec<Grup>,
    /// İstek atılmayacak dosyalar ve nedenleri.
    pub atlanan: Vec<(i64, String)>,
}

/// Dosyaları avukata göre gruplar (ilk görülme sırasıyla; dosya sırası korunur). Saf.
pub fn grupla(kalemler: Vec<(i64, Yonlendirme)>) -> Gruplama {
    let mut g = Gruplama::default();
    for (d, y) in kalemler {
        let (anahtar, avukat_id, ad) = match y {
            Yonlendirme::Atla { neden } => {
                g.atlanan.push((d, neden));
                continue;
            }
            Yonlendirme::Varsayilan => (None, None, String::new()),
            Yonlendirme::Avukat { id, anahtar, ad } => (Some(anahtar), Some(id), ad),
        };
        match g.gruplar.iter_mut().find(|x| x.anahtar == anahtar) {
            Some(x) => x.dosyalar.push(d),
            None => g.gruplar.push(Grup { anahtar, avukat_id, ad, dosyalar: vec![d] }),
        }
    }
    g
}

impl Gruplama {
    /// Plan kutusu için dağılım: `{"avukatlar": [{ad, avukat_id, sayi}], "atlanan": [{neden, sayi}],
    /// "atlanan_dosyalar": [{dosya, neden}], "metin": "12 dosya Av. A, 5 dosya Av. B ile; 2 dosyaya istek atılmayacak"}`.
    pub fn ozet(&self, varsayilan: &str) -> Value {
        let ad = |g: &Grup| match &g.anahtar {
            None => varsayilan.to_string(),
            Some(k) if g.ad.trim().is_empty() => k.clone(),
            Some(_) => avukat_etiketi(&g.ad),
        };
        let avukatlar: Vec<Value> =
            self.gruplar.iter().map(|g| json!({"ad": ad(g), "avukat_id": g.avukat_id, "sayi": g.dosyalar.len()})).collect();
        let mut nedenler: Vec<(String, usize)> = Vec::new();
        for (_, n) in &self.atlanan {
            match nedenler.iter_mut().find(|x| &x.0 == n) {
                Some(x) => x.1 += 1,
                None => nedenler.push((n.clone(), 1)),
            }
        }
        let mut metin = self.gruplar.iter().map(|g| format!("{} dosya {}", g.dosyalar.len(), ad(g))).collect::<Vec<_>>().join(", ");
        if !metin.is_empty() {
            metin.push_str(" ile");
        }
        if !self.atlanan.is_empty() {
            if !metin.is_empty() {
                metin.push_str("; ");
            }
            metin.push_str(&format!("{} dosyaya istek atılmayacak", self.atlanan.len()));
        }
        json!({
            "avukatlar": avukatlar,
            "atlanan": nedenler.into_iter().map(|(n, s)| json!({"neden": n, "sayi": s})).collect::<Vec<_>>(),
            "atlanan_dosyalar": self.atlanan.iter().map(|(d, n)| json!({"dosya": d, "neden": n})).collect::<Vec<_>>(),
            "metin": metin,
        })
    }
}

/// Toplu işin plan kutusu için dağılım (`/__cu__/veri/avukat_dagilimi`). Tek avukatlı büroda boş metin döner.
pub fn dagilim<C: GenericClient>(c: &mut C, dosyalar: &[i64], kapsam: &AvukatKapsami, gonderim: bool) -> Result<Value, String> {
    if !coklu_mu() {
        return Ok(json!({"coklu": false, "metin": "", "avukatlar": [], "atlanan": [], "atlanan_dosyalar": []}));
    }
    let mut v = grupla(dosyalari_yonlendir(c, dosyalar, kapsam, gonderim)?).ozet(&varsayilan_ad());
    v["coklu"] = json!(true);
    Ok(v)
}

// ── Arayüz: çip, liste sütunu, yetki ekranı ─────────────────────────────────────────────────────

/// Renk seçilmemiş avukatların çip renkleri (sırayla; tema.css'teki koyu zeminde de okunur tonlar).
const PALET: [&str; 6] = ["#2f6fb2", "#b5532f", "#3d8b5a", "#8a4fb0", "#a3832a", "#2f8f94"];

/// Çipteki kısaltma: ilk ve son kelimenin baş harfleri ("AYŞE NUR KAYA" → "AK"); tek kelimede ilk iki harf.
pub fn kisaltma(ad: &str) -> String {
    let kelimeler: Vec<&str> = ad.split_whitespace().filter(|k| !k.eq_ignore_ascii_case("av.")).collect();
    let buyuk = |c: char| match c {
        'i' => "İ".to_string(),
        'ı' => "I".to_string(),
        c => c.to_uppercase().collect(),
    };
    match kelimeler.as_slice() {
        [] => "?".into(),
        [tek] => tek.chars().take(2).map(buyuk).collect(),
        [ilk, .., son] => [ilk.chars().next(), son.chars().next()].into_iter().flatten().map(buyuk).collect(),
    }
}

/// Avukatın çip rengi: seçilmişse o, değilse kimliğe göre paletten.
pub fn renk_sec(id: i64, renk: &str) -> String {
    let r = renk.trim();
    if !r.is_empty() {
        return r.to_string();
    }
    PALET[(id.unsigned_abs() as usize) % PALET.len()].to_string()
}

/// Liste sütunu / çip için kısa bilgi.
pub fn cip(a: &Avukat) -> Value {
    json!({"id": a.id, "ad": a.ad, "etiket": avukat_etiketi(&a.ad), "kisa": kisaltma(&a.ad), "renk": renk_sec(a.id, &a.renk)})
}

/// Avukat kimliği → çip (etkin avukatlar).
pub fn cipler<C: GenericClient>(c: &mut C) -> Result<HashMap<i64, Value>, String> {
    Ok(avukatlar(c)?.iter().filter(|a| a.aktif).map(|a| (a.id, cip(a))).collect())
}

// ── İsteğin avukat kapsamı ve liste sütunu (aşama 6, 14.12.2026) ─────────────────────────────────────────────────
// `icra_api::handle` her `/__cu__/veri/` isteğinde çalışanın kapsamını bu iş parçacığına yazar (istek spawn_blocking
// içinde baştan sona aynı iş parçacığında, eşzamanlı yürür; koruyucu düşünce silinir). Listeler (`icra_listeler::suz`
// ve kendi süzgeçleri) buna bakar: kapsam dışı avukatların dosyaları hiç görünmez, hiçbir avukata bağlı olmayan dosya
// görünür. Arka plan işlerinde (istek dışı) kapsam yoktur: süzülmez.

thread_local! {
    static ISTEK_KAPSAMI: std::cell::RefCell<Option<AvukatKapsami>> = const { std::cell::RefCell::new(None) };
}

/// Kapsamı istek boyunca tutar; düşünce siler.
pub struct KapsamKoruyucu(());

impl Drop for KapsamKoruyucu {
    fn drop(&mut self) {
        ISTEK_KAPSAMI.with(|k| *k.borrow_mut() = None);
    }
}

/// Bu iş parçacığındaki isteğin kapsamını yazar (None ya da `hepsi`: süzülmez).
pub fn istek_kapsami_kur(kapsam: Option<AvukatKapsami>) -> KapsamKoruyucu {
    ISTEK_KAPSAMI.with(|k| *k.borrow_mut() = kapsam.filter(|k| !k.hepsi));
    KapsamKoruyucu(())
}

/// Bu isteğin kısıtlı kapsamı (yoksa None: bütün avukatlar).
pub fn istek_kapsami() -> Option<AvukatKapsami> {
    ISTEK_KAPSAMI.with(|k| k.borrow().clone())
}

/// Satırları isteğin kapsamıyla süzer (kapsam yoksa dokunmaz, veritabanına da gitmez). `dosya`: satırın dosya kimliği.
pub fn kapsamla_suz<C: GenericClient, T>(mut satirlar: Vec<T>, c: &mut C, dosya: impl Fn(&T) -> i64) -> Result<Vec<T>, String> {
    if let Some(k) = istek_kapsami() {
        let harita = dosya_avukat_haritasi(c)?;
        let bos = Vec::new();
        satirlar.retain(|s| satir_kapsamda(&k, harita.get(&dosya(s)).unwrap_or(&bos)));
    }
    Ok(satirlar)
}

/// Liste ekranlarının "Avukat" sütunu: dosya → avukatlar ve avukat → çip. Bir kez okunur, satırlara dağıtılır.
pub struct ListeAvukatlari {
    pub harita: HashMap<i64, Vec<i64>>,
    pub cipler: HashMap<i64, Value>,
}

/// Avukatı bilinmeyen satırın süzgeç etiketi.
pub const AVUKAT_BILINMIYOR: &str = "(avukatı bilinmiyor)";

impl ListeAvukatlari {
    pub fn oku<C: GenericClient>(c: &mut C) -> Result<Self, String> {
        Ok(ListeAvukatlari { harita: dosya_avukat_haritasi(c)?, cipler: cipler(c)? })
    }
    /// Dosyanın avukatları (`avukat.id`, küçükten büyüğe).
    pub fn dosyanin(&self, dosya: i64) -> Vec<i64> {
        self.harita.get(&dosya).cloned().unwrap_or_default()
    }
    /// Avukatların görünen adları ("Av. A, Av. B"); sıralama, Excel ve PDF için.
    pub fn adlar(&self, idler: &[i64]) -> String {
        idler.iter().filter_map(|i| self.cipler.get(i)).filter_map(|c| c["etiket"].as_str()).collect::<Vec<_>>().join(", ")
    }
    /// Süzgeç değerinin (avukat kimliği, "" = bilinmiyor) etiketi.
    pub fn etiket(&self, deger: &str) -> String {
        deger
            .parse::<i64>()
            .ok()
            .and_then(|i| self.cipler.get(&i))
            .and_then(|c| c["etiket"].as_str().map(str::to_string))
            .unwrap_or_else(|| if deger.is_empty() { AVUKAT_BILINMIYOR.into() } else { format!("Avukat {deger}") })
    }
    /// Birden çok avukat var mı (sütun yalnız o zaman görünür).
    pub fn coklu(&self) -> bool {
        self.cipler.len() > 1
    }
    /// Liste yanıtına `avukat_cipleri` + `coklu_avukat` ekler; `secenekler.avukat` etiketlerini ada çevirir.
    pub fn yanit_ekle(&self, yanit: &mut Value) {
        let Some(o) = yanit.as_object_mut() else { return };
        if let Some(liste) = o.get_mut("secenekler").and_then(|s| s.get_mut("avukat")).and_then(Value::as_array_mut) {
            for s in liste.iter_mut() {
                let d = s.get("deger").and_then(Value::as_str).unwrap_or("").to_string();
                if let Some(x) = s.as_object_mut() {
                    x.insert("etiket".into(), Value::String(self.etiket(&d)));
                }
            }
        }
        let cipler: serde_json::Map<String, Value> = self.cipler.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
        o.insert("avukat_cipleri".into(), Value::Object(cipler));
        o.insert("coklu_avukat".into(), Value::Bool(self.coklu()));
    }
}

/// Satırın "avukat" süzgeç değerleri: avukat kimlikleri; bağ yoksa tek boş değer ("avukatı bilinmiyor").
pub fn avukat_degerleri(idler: &[i64]) -> Vec<String> {
    if idler.is_empty() {
        vec![String::new()]
    } else {
        idler.iter().map(i64::to_string).collect()
    }
}

/// Dosya → bağlı etkin avukatlar (liste sütunu).
pub fn dosya_avukat_haritasi<C: GenericClient>(c: &mut C) -> Result<HashMap<i64, Vec<i64>>, String> {
    Ok(c
        .query(
            "SELECT da.dosya_id, array_agg(da.avukat_id ORDER BY da.avukat_id) FROM dosya_avukat da
               JOIN avukat a ON a.id = da.avukat_id WHERE a.aktif GROUP BY da.dosya_id",
            &[],
        )
        .map_err(hata)?
        .iter()
        .map(|s| (s.get(0), s.get(1)))
        .collect())
}

/// Liste satırı kapsamda mı (sunucu tarafı süzgeç): kapsam bütün avukatlarsa ya da dosyanın avukatlarından biri
/// izinliyse. Avukatı henüz bilinmeyen dosya (bağ yok) gösterilir: dosya listesi avukatlarla alınana kadar kimseden
/// gizlenmesin (ara karar).
pub fn satir_kapsamda(kapsam: &AvukatKapsami, avukatlar: &[i64]) -> bool {
    kapsam.hepsi || avukatlar.is_empty() || avukatlar.iter().any(|a| kapsam.idler.contains(a))
}

/// Çip menüsü ve tepsi listesi: etkin avukatlar + durumları; yalnız kapsamdakiler. Veritabanında henüz kaydı olmayan
/// oturumlar (ilk girişten önce) yalnız bütün avukatları gören kullanıcıya gösterilir.
pub fn avukat_ozetleri<C: GenericClient>(c: &mut C, kapsam: &AvukatKapsami) -> Result<Vec<Value>, String> {
    let varsayilan = crate::uyap_proxy::varsayilan_avukat_anahtari();
    let mut out = Vec::new();
    let mut gorulen: Vec<String> = Vec::new();
    for a in avukatlar(c)?.into_iter().filter(|a| a.aktif && kapsam.izinli(a.id)) {
        let d = oturum_durumu(&a.uyap_avukat_id);
        gorulen.push(a.uyap_avukat_id.clone());
        let mut v = cip(&a);
        v["uyap"] = json!(a.uyap_avukat_id);
        v["durum"] = json!(d);
        v["durum_etiket"] = json!(d.etiket());
        v["varsayilan"] = json!(varsayilan.as_deref() == Some(a.uyap_avukat_id.as_str()));
        v["renk_secili"] = json!(!a.renk.is_empty());
        out.push(v);
    }
    if kapsam.hepsi {
        for (k, s) in crate::uyap_proxy::avukat_oturumlari() {
            if gorulen.contains(&k) {
                continue;
            }
            let ad = s.avukat_adi.lock().clone().unwrap_or_default();
            let d = oturum_durumu(&k);
            out.push(json!({"id": Value::Null, "ad": ad, "etiket": if ad.is_empty() { "Avukat (giriş bekleniyor)".to_string() } else { avukat_etiketi(&ad) },
                            "kisa": kisaltma(&ad), "renk": "#777777", "uyap": k, "durum": d, "durum_etiket": d.etiket(),
                            "varsayilan": varsayilan.as_deref() == Some(k.as_str()), "renk_secili": false}));
        }
    }
    Ok(out)
}

/// Avukatın çip rengini yazar (`#rrggbb` ya da boş: paletten).
pub fn renk_ayarla<C: GenericClient>(c: &mut C, avukat_id: i64, renk: &str) -> Result<(), String> {
    let r = renk.trim();
    let gecerli = r.is_empty() || (r.len() == 7 && r.starts_with('#') && r[1..].chars().all(|c| c.is_ascii_hexdigit()));
    if !gecerli {
        return Err("Renk #rrggbb biçiminde olmalı.".into());
    }
    let n = c.execute("UPDATE avukat SET renk = $2 WHERE id = $1", &[&avukat_id, &r]).map_err(hata)?;
    if n == 0 {
        return Err("Avukat bulunamadı.".into());
    }
    Ok(())
}

/// Yetki ekranı (yönetici): çalışanlar, avukatlar ve izinler (`[[kullanici_id, avukat_id], …]`).
pub fn yetki_matrisi<C: GenericClient>(c: &mut C) -> Result<Value, String> {
    let kullanicilar = crate::is_veri::kullanicilar(c)?;
    let avukatlar: Vec<Value> = avukatlar(c)?.iter().filter(|a| a.aktif).map(cip).collect();
    let izinler: Vec<Value> = c
        .query("SELECT kullanici_id, avukat_id FROM kullanici_avukat ORDER BY 1, 2", &[])
        .map_err(hata)?
        .iter()
        .map(|s| json!([s.get::<_, i64>(0), s.get::<_, i64>(1)]))
        .collect();
    Ok(json!({"kullanicilar": kullanicilar, "avukatlar": avukatlar, "izinler": izinler,
              "kural": "Yönetici bütün avukatları görür. Hiç yetki tanımlanmamışsa herkes bütün avukatları görür; bir yetki tanımlanınca her çalışan yalnız işaretli avukatlarını görür."}))
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn imzalayan_kurallari() {
        // Kullanıcı seçimi önce gelir.
        assert_eq!(imzalayan_kurali(Some(2), &[1, 2]), Imzalayan::Avukat(2));
        assert_eq!(imzalayan_kurali(Some(2), &[]), Imzalayan::Avukat(2));
        // Seçilen artık bağlı değilse tek bağlıya sessizce geçilmez.
        assert_eq!(imzalayan_kurali(Some(3), &[1]), Imzalayan::Sor(vec![1]));
        // Seçim yok: tek avukat → o; birden çok ya da hiç → sor.
        assert_eq!(imzalayan_kurali(None, &[7]), Imzalayan::Avukat(7));
        assert_eq!(imzalayan_kurali(None, &[1, 2]), Imzalayan::Sor(vec![1, 2]));
        assert_eq!(imzalayan_kurali(None, &[]), Imzalayan::Sor(vec![]));
    }

    fn av(id: i64, anahtar: &str, ad: &str) -> AvukatBilgi {
        AvukatBilgi { id, anahtar: anahtar.into(), ad: ad.into() }
    }

    #[test]
    fn yetki_kurallari() {
        // Yönetici ve boş tablo: hepsi.
        assert!(yetki_kurali(true, false, vec![]).hepsi);
        assert!(yetki_kurali(false, true, vec![]).hepsi);
        // Tabloda satır var: yalnız tanımlananlar; satırı olmayan hiçbirini görmez.
        let k = yetki_kurali(false, false, vec![(2, "222".into())]);
        assert!(!k.hepsi && k.izinli(2) && !k.izinli(1));
        assert!(k.izinli_anahtar("222") && !k.izinli_anahtar("111") && !k.izinli_anahtar("varsayilan"));
        let bos = yetki_kurali(false, false, vec![]);
        assert!(!bos.izinli(1) && !bos.izinli_anahtar("111"));
        assert!(AvukatKapsami::hepsi().izinli_anahtar("gecici-1"));
        // Liste süzgeci: avukatı bilinmeyen dosya gizlenmez.
        assert!(satir_kapsamda(&k, &[]) && satir_kapsamda(&k, &[1, 2]) && !satir_kapsamda(&k, &[1]));
    }

    #[test]
    fn yonlendirme_kurallari() {
        let avukatlar = [av(1, "111", "AYŞE KAYA"), av(2, "222", "MEHMET DEMİR")];
        let hepsi = AvukatKapsami::hepsi();
        let acik = |_: &str| OturumDurumu::Acik;
        let a1 = Yonlendirme::Avukat { id: 1, anahtar: "111".into(), ad: "AYŞE KAYA".into() };
        let a2 = Yonlendirme::Avukat { id: 2, anahtar: "222".into(), ad: "MEHMET DEMİR".into() };
        // İmzalayan belli: o avukat (okuma ve gönderim).
        assert_eq!(yonlendir(&Imzalayan::Avukat(1), true, &hepsi, &avukatlar, &acik), a1);
        assert_eq!(yonlendir(&Imzalayan::Avukat(2), false, &hepsi, &avukatlar, &acik), a2);
        // Oturumu yok / kilitli / yetkisiz: atlanır, başka avukata DÜŞÜLMEZ.
        let yok = |k: &str| if k == "111" { OturumDurumu::Yok } else { OturumDurumu::Acik };
        assert!(matches!(yonlendir(&Imzalayan::Avukat(1), true, &hepsi, &avukatlar, &yok), Yonlendirme::Atla { neden } if neden.contains("oturumu açık değil")));
        let kilitli = |_: &str| OturumDurumu::Kilitli;
        assert!(matches!(yonlendir(&Imzalayan::Avukat(1), false, &hepsi, &avukatlar, &kilitli), Yonlendirme::Atla { neden } if neden.contains("kilitli")));
        let yalniz2 = yetki_kurali(false, false, vec![(2, "222".into())]);
        assert!(matches!(yonlendir(&Imzalayan::Avukat(1), true, &yalniz2, &avukatlar, &acik), Yonlendirme::Atla { neden } if neden.contains("yetkiniz yok")));
        // Kapalı / geçici hatalı oturum kullanılabilir (ilk istekte giriş denenir).
        let kapali = |_: &str| OturumDurumu::Kapali;
        assert_eq!(yonlendir(&Imzalayan::Avukat(1), true, &hepsi, &avukatlar, &kapali), a1);
        // Bağlı avukat yok: okuma varsayılanla, gönderim atlanır.
        assert_eq!(yonlendir(&Imzalayan::Sor(vec![]), false, &hepsi, &avukatlar, &acik), Yonlendirme::Varsayilan);
        assert!(matches!(yonlendir(&Imzalayan::Sor(vec![]), true, &hepsi, &avukatlar, &acik), Yonlendirme::Atla { .. }));
        // Birden çok vekil, seçim yok: gönderim sorulur; okuma yetkili ve oturumu açık ilk avukatla.
        match yonlendir(&Imzalayan::Sor(vec![1, 2]), true, &hepsi, &avukatlar, &acik) {
            Yonlendirme::Atla { neden } => assert!(neden.contains("Av. AYŞE KAYA") && neden.contains("imzalayan"), "{neden}"),
            y => panic!("{y:?}"),
        }
        assert_eq!(yonlendir(&Imzalayan::Sor(vec![1, 2]), false, &hepsi, &avukatlar, &acik), a1);
        assert_eq!(yonlendir(&Imzalayan::Sor(vec![1, 2]), false, &yalniz2, &avukatlar, &acik), a2);
        assert_eq!(yonlendir(&Imzalayan::Sor(vec![1, 2]), false, &hepsi, &avukatlar, &yok), a2);
        // Etkin olmayan imzalayan.
        assert!(matches!(yonlendir(&Imzalayan::Avukat(9), false, &hepsi, &avukatlar, &acik), Yonlendirme::Atla { .. }));
    }

    #[test]
    fn tarayici_avukat_secimi() {
        let o = vec!["111".to_string(), "222".to_string()];
        let hepsi = AvukatKapsami::hepsi();
        let yalniz2 = yetki_kurali(false, false, vec![(2, "222".into())]);
        // Başlık: yalnız o; geçersizse hata (başka avukata düşülmez).
        assert_eq!(avukat_secimi(Some("222"), Some("111"), &hepsi, &o, Some("111")), Ok("222".into()));
        assert!(avukat_secimi(Some("333"), None, &hepsi, &o, Some("111")).is_err());
        assert!(avukat_secimi(Some("111"), None, &yalniz2, &o, Some("111")).is_err());
        // Çerez geçerliyse o; geçersizse varsayılan; varsayılan yetkisizse yetkili ilk oturum.
        assert_eq!(avukat_secimi(None, Some("222"), &hepsi, &o, Some("111")), Ok("222".into()));
        assert_eq!(avukat_secimi(None, Some("999"), &hepsi, &o, Some("111")), Ok("111".into()));
        assert_eq!(avukat_secimi(None, Some("111"), &yalniz2, &o, Some("111")), Ok("222".into()));
        assert_eq!(avukat_secimi(None, None, &yalniz2, &o, Some("111")), Ok("222".into()));
        // Hiç yetkili oturum yok.
        assert!(avukat_secimi(None, None, &yetki_kurali(false, false, vec![]), &o, Some("111")).is_err());
    }

    #[test]
    fn gruplama_ve_dagilim() {
        let a = |id: i64, k: &str, ad: &str| Yonlendirme::Avukat { id, anahtar: k.into(), ad: ad.into() };
        let g = grupla(vec![
            (10, a(1, "111", "AYŞE KAYA")),
            (11, a(2, "222", "MEHMET DEMİR")),
            (12, a(1, "111", "AYŞE KAYA")),
            (13, Yonlendirme::Atla { neden: "seçin".into() }),
            (14, Yonlendirme::Varsayilan),
            (15, Yonlendirme::Atla { neden: "seçin".into() }),
        ]);
        assert_eq!(g.gruplar.len(), 3);
        assert_eq!(g.gruplar[0].dosyalar, vec![10, 12]);
        assert_eq!(g.gruplar[0].anahtar.as_deref(), Some("111"));
        assert_eq!(g.gruplar[1].dosyalar, vec![11]);
        assert_eq!(g.gruplar[2].anahtar, None);
        assert_eq!(g.atlanan, vec![(13, "seçin".to_string()), (15, "seçin".to_string())]);
        let o = g.ozet("Av. VARSAYILAN");
        assert_eq!(o["metin"], "2 dosya Av. AYŞE KAYA, 1 dosya Av. MEHMET DEMİR, 1 dosya Av. VARSAYILAN ile; 2 dosyaya istek atılmayacak");
        assert_eq!(o["atlanan"][0]["sayi"], 2);
        assert_eq!(o["atlanan_dosyalar"].as_array().unwrap().len(), 2);
        assert_eq!(grupla(vec![]).ozet("x")["metin"], "");
    }

    #[test]
    fn liste_avukatlari_ve_istek_kapsami() {
        let la = ListeAvukatlari {
            harita: HashMap::from([(10, vec![1, 2]), (11, vec![2])]),
            cipler: HashMap::from([(1, json!({"id": 1, "etiket": "Av. Ali Can"})), (2, json!({"id": 2, "etiket": "Av. Banu Er"}))]),
        };
        assert_eq!(la.dosyanin(10), vec![1, 2]);
        assert!(la.dosyanin(99).is_empty());
        assert_eq!(la.adlar(&[1, 2]), "Av. Ali Can, Av. Banu Er");
        assert_eq!(avukat_degerleri(&[]), vec![String::new()]);
        assert_eq!(avukat_degerleri(&[2]), vec!["2".to_string()]);
        let mut y = json!({"secenekler": {"avukat": [{"deger": "1", "etiket": "1", "adet": 3}, {"deger": "", "etiket": "(boş)", "adet": 1}]}});
        la.yanit_ekle(&mut y);
        assert_eq!(y["secenekler"]["avukat"][0]["etiket"], "Av. Ali Can");
        assert_eq!(y["secenekler"]["avukat"][1]["etiket"], AVUKAT_BILINMIYOR);
        assert_eq!(y["coklu_avukat"], true);
        assert_eq!(y["avukat_cipleri"]["2"]["etiket"], "Av. Banu Er");
        // İsteğin kapsamı yalnız koruyucu yaşarken; `hepsi` hiç yazılmaz (süzülmez).
        assert!(istek_kapsami().is_none());
        {
            let _k = istek_kapsami_kur(Some(yetki_kurali(false, false, vec![(2, "222".into())])));
            assert_eq!(istek_kapsami().map(|k| k.idler), Some(vec![2]));
        }
        assert!(istek_kapsami().is_none());
        let _h = istek_kapsami_kur(Some(AvukatKapsami::hepsi()));
        assert!(istek_kapsami().is_none());
    }

    #[test]
    fn cip_kisaltma_ve_renk() {
        assert_eq!(kisaltma("AYŞE NUR KAYA"), "AK");
        assert_eq!(kisaltma("ismail ışık"), "İI");
        assert_eq!(kisaltma("Av. Mehmet Demir"), "MD");
        assert_eq!(kisaltma("ALİ"), "AL");
        assert_eq!(kisaltma(""), "?");
        assert_eq!(renk_sec(3, "#123456"), "#123456");
        assert!(renk_sec(3, "").starts_with('#'));
        assert_ne!(renk_sec(1, ""), renk_sec(2, ""));
    }

    #[test]
    fn sema_0055_gonderim_avukati() {
        let sql = include_str!("sema/0055_gonderim_avukati.sql");
        for t in ["haciz_talebi_gonderim", "kesinlestirme_talebi", "yeniden_teblig_talebi", "gonderim_avukati("] {
            assert!(sql.contains(t), "{t}");
        }
        assert!(crate::veritabani::SEMALAR.iter().any(|(s, ad, _)| *s == 55 && *ad == "gonderim_avukati"));
    }

    #[test]
    fn sema_0054_tablolari() {
        let sql = include_str!("sema/0054_coklu_avukat.sql");
        for t in ["CREATE TABLE \"avukat\"", "CREATE TABLE \"dosya_avukat\"", "CREATE TABLE \"kullanici_avukat\"", "\"imzalayan_avukat_id\""] {
            assert!(sql.contains(t), "{t}");
        }
        assert!(!sql.to_ascii_lowercase().contains("pin\""), "PIN sütunu olmamalı");
        let var = crate::veritabani::SEMALAR.iter().any(|(s, ad, _)| *s == 54 && *ad == "coklu_avukat");
        assert!(var);
    }
}
