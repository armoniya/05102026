//! Borçlu sorguları, 1. aşama: ortak altyapı ve banka (28.11.2026, şema 0024).
//!
//! Akış (dosya panelindeki "Banka sorgula" → tek dosya işi, `icra_guncelle::tek_dosya`):
//!   1. Dosya ve borçlu **aktif** olmalı (`dosya.islem_durumu`, `dosya_taraf.islem_durumu`); pasif / beklemede olan
//!      sorgulanmaz (kullanıcı kararı 28.11.2026).
//!   2. UYAP'ın takibi kesinleşmiş borçlu listesi okunur (`getTakibiKesinlesenBorcluListesi_brd`, hak düşmez): listede
//!      olmayan borçlu için sorgu atılmaz (UYAP "kesinleştirilmediği için sorgulama yapamazsınız" der). Listeden borçlunun
//!      UYAP kimliği (`guncelKisiKurumId` = sorgulardaki `kisiKurumId`) alınır; kesinleşme bilgisi de yazılır.
//!   3. Kalan ücretsiz hak (`ws_sorgu_bakiyesi`, hak düşmez) dosyada bir kez başta, sonra her sorgunun ARDINDAN okunur;
//!      bir sorgunun "sonra" değeri sıradaki sorgunun "önce" değeridir (hak zinciri, 28.11.2026: sorgu başına iki
//!      okuma yerine bir okuma). Hak 0 ise durulur; ücretli onaya hiç girilmez. Hak dosya başına sayılır (5 ücretsiz).
//!   4. Aynı borçlu bugün aynı türde sorgulandıysa, kullanıcı açıkça istemedikçe yeniden sorulmaz.
//!   5. Sonuç `borclu_sorgu` (üst kayıt: tarih, durum, kalan hak önce/sonra, logosuz ham yanıt) ve türün tablosuna yazılır.
//!
//! Banka: sorgu yalnız banka adı + EFT kodu verir (GİB: aktif hesabı olan bankalar; hesap / bakiye yok). Haciz talebi
//! için UYAP'ın kendi banka listesindeki karşılığı gerekir (`getBankaHacziParams_brd`; adlar farklı yazılır:
//! "T.C. ZİRAAT BANKASI A.Ş." ↔ "TÜRKİYE CUMHURİYETİ ZİRAAT BANKASI ANONİM ŞİRKETİ"). `banka_rehberi` EFT kodunu bu
//! listeye eşler; otomatik eşleşme kullanıcının onayına sunulur, karşılığı olmayan banka "listede yok" işaretlenir.

use std::collections::HashMap;

use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_guncelle::{dosya_istegi_at, sayfa_gecersiz, vt, Tarama, Uyap};
use crate::icra_kesinlestirme::{eslesir, kisi_kurum_id, BizimBorclu};
use crate::icra_tebligat as teb;

pub const BAKIYE: &str = "ws_sorgu_bakiyesi.ajx";
pub const BANKA: &str = "borclu_bilgileri_goruntule_banka.ajx";
pub const BANKA_PARAMS: &str = "getBankaHacziParams_brd.ajx";
pub const EGM: &str = "borclu_bilgileri_goruntule_egm_brd.ajx";
pub const MAHRUMIYET: &str = "borclu_bilgileri_goruntule_arac_mahrumiyet_brd.ajx";
pub const TAKBIS: &str = "borclu_bilgileri_goruntule_takbis.ajx";
pub const HISSE: &str = "borclu_bilgileri_goruntule_tasinmaz_hisse_brd.ajx";
pub const TAKYIDAT: &str = "borclu_bilgileri_goruntule_tasinmaz_takyidat_brd.ajx";
pub const TALEP_LISTESI: &str = "getPortalAvukatTalepList.ajx";
/// Desteklenen sorgu türleri (1. aşama banka; 2. aşama araç ve tapu, 28.11.2026).
pub const TURLER: &[&str] = &["banka", "arac", "tapu", "sgk", "sgk_haciz", "posta_ceki", "firma", "mernis", "icra_dosyasi"];
pub const ICRA_DOSYASI: &str = "borclu_bilgileri_goruntule_icra_dosyasi.ajx";
/// İcra Dosyası sorgusunda sayfa büyüklüğü (UYAP ekranı da 100 kullanır) ve en çok sayfa.
const ICRA_DOSYASI_SAYFA: usize = 100;
const ICRA_DOSYASI_EN_COK_SAYFA: i64 = 20;
pub const FIRMA: &str = "borclu_bilgileri_goruntule_firma.ajx";
pub const POSTA_CEKI: &str = "borclu_bilgileri_goruntule_posta_ceki.ajx";
/// Takibin kesinleşmesini gerektirmeyen sorgular (kullanıcı 07.12.2026: "mernis … için kesinleşme gerekmiyor"). Kimlik
/// kesinleşen borçlu listesinde yoksa dosyanın borçlu listesinden alınır (Kesinleştirme sekmesinin MERNİS akışı gibi).
pub const KESINLESME_GEREKMEZ: &[&str] = &["mernis"];

fn kesinlesme_gerekir(tur: &str) -> bool {
    !KESINLESME_GEREKMEZ.contains(&tur)
}

/// UYAP'ın "takip kesinleştirilmediği için sorgulama yapamazsınız" kodu.
pub const KESINLESMEMIS_KODU: &str = "PRTL_AVKT_10104";
/// Haciz talebi ayarları (`buro_ayar`).
pub const HACIZ_AYARI: &str = "haciz_talep_ayarlari";
/// UYAP banka listesi bu kadar günden eskiyse yeniden alınır.
const BANKA_LISTESI_GUN: i32 = 30;
/// Kesinleşen borçlu listesinden okunan kesinleşme ve UYAP kimliği bu kadar gün yeniden okunmadan kullanılır
/// (tasarruf, 29.11.2026). Süre dolunca dosyaya ilk gelişte liste bir kez okunur ve ikisi de tazelenir.
pub const KAYITLI_KIMLIK_GUN: i32 = 30;

/// `dosya_taraf` satırı (`takma`) için SQL koşulu: takibinin kesinleştiği UYAP'tan yakın zamanda okunmuş ve UYAP
/// kimliği kayıtlı. Böyle borçlunun dosyasında kesinleşen borçlu listesi yeniden okunmaz ([`sorgu_adimi`]).
pub fn kayitli_kimlik_sql(takma: &str) -> String {
    format!(
        "({takma}.uyap_kesinlesti IS TRUE AND {takma}.uyap_kisi_kurum_id IS NOT NULL
          AND {takma}.uyap_kesinlesme_zamani >= now() - make_interval(days => {KAYITLI_KIMLIK_GUN}))"
    )
}

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// Panelden gelen sorgu isteği: hangi borçlular (dosya_taraf kimlikleri), hangi türler; `tekrar`: bugün sorgulanmış
/// olsa da yeniden sor.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SorguIstegi {
    pub borclular: Vec<i64>,
    pub turler: Vec<String>,
    pub tekrar: bool,
    /// SGK sorgusunda yapılacak alt sorgular (`sorgu_sgk::ALT_SORGULAR` kodları; kullanıcı seçer).
    pub sgk_alt: Vec<String>,
    /// İcra Dosyası sorgusunda il (plaka kodu): kurum borçluda zorunlu, kişi borçluda verilmez (bütün daireler).
    pub il: Option<i64>,
    /// Toplu sorgu sırası (`icra_sorgu_sira`): yapılacak (borçlu, tür) kalemleri, VERİLEN sırayla. Doluysa
    /// `borclular × turler` yerine bunlar yapılır ve rapora sorgu başına satır yazılmaz (özeti sıra tutar).
    pub kalemler: Vec<(i64, String)>,
}

/// Sorgu adımının öğrendikleri: toplu sıra kalemlerini buna göre kapatır ya da bekletir.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AdimSonucu {
    /// Dosyanın son okunan kalan hakkı (hiç okunmadıysa None).
    pub hak: Option<i64>,
    /// UYAP veri yerine hata / boş yanıt verdi (kesinleşen borçlular ya da kalan hak okunamadı): nedeni.
    pub okunamadi: Option<String>,
    /// Yapılamayacağı anlaşılan kalemler: (borçlu bağı, tür, neden). Tür boşsa borçlunun bütün kalemleri.
    pub atlanan: Vec<(i64, String, String)>,
    /// Kesinleşen borçlu listesi okunmadı: seçilen borçluların kesinleşmesi ve UYAP kimliği kayıtlıydı (1 istek az).
    pub liste_okunmadi: bool,
}

/// `{"borclular": [bag…], "turler": ["banka"], "tekrar"?: bool}` → istek (yoksa None).
pub fn istek_coz(v: &Value) -> Result<Option<SorguIstegi>, String> {
    if v.is_null() {
        return Ok(None);
    }
    let borclular: Vec<i64> = v["borclular"]
        .as_array()
        .ok_or("Sorgulanacak borçlu seçilmedi.")?
        .iter()
        .map(|x| x.as_i64().filter(|n| *n > 0))
        .collect::<Option<_>>()
        .ok_or("Borçlu kimliği geçersiz.")?;
    if borclular.is_empty() || borclular.len() > 50 {
        return Err("Sorgulanacak borçlu seçilmedi.".into());
    }
    let turler: Vec<String> = v["turler"]
        .as_array()
        .ok_or("Sorgu türü seçilmedi.")?
        .iter()
        .map(|x| x.as_str().filter(|t| TURLER.contains(t)).map(str::to_string))
        .collect::<Option<_>>()
        .ok_or("Sorgu türü geçersiz.")?;
    if turler.is_empty() {
        return Err("Sorgu türü seçilmedi.".into());
    }
    let sgk_alt: Vec<String> = match v["sgk_alt"].as_array() {
        Some(a) => a
            .iter()
            .map(|x| x.as_str().filter(|k| crate::sorgu_sgk::alt_bul(k).is_some()).map(str::to_string))
            .collect::<Option<_>>()
            .ok_or("SGK alt sorgusu geçersiz.")?,
        None => Vec::new(),
    };
    if turler.iter().any(|t| t == "sgk") && sgk_alt.is_empty() {
        return Err("SGK sorgusunda en az bir alt sorgu seçilmeli.".into());
    }
    let il = match &v["il"] {
        Value::Null => None,
        x => Some(x.as_i64().filter(|n| (1..=81).contains(n)).ok_or("İl geçersiz (1–81).")?),
    };
    Ok(Some(SorguIstegi { borclular, turler, tekrar: v["tekrar"].as_bool().unwrap_or(false), sgk_alt, il, kalemler: Vec::new() }))
}

// ── Yanıt çözme (saf) ───────────────────────────────────────────────────────────────────────────

/// `ws_sorgu_bakiyesi` yanıtından kalan ücretsiz sorgu hakkı.
pub fn kalan_hak(v: &Option<Value>) -> Option<i64> {
    let x = &v.as_ref()?["sorguKalanIslemSayisi"];
    x.as_i64().or_else(|| x.as_str().and_then(|s| s.trim().parse().ok()))
}

/// Sorgu yanıtının durumu: (var | yok | hata | reddedildi, hata metni). UYAP'ın `sorguSonucu` / `hasData` işaretlerine
/// güvenilmez (canlı 28.11.2026: araç varken false, banka varken hasData true ama SSK'da false); içerik esas alınır.
pub fn sonuc_coz(tur: &str, v: &Option<Value>) -> (&'static str, String) {
    if let Some(n) = sayfa_gecersiz(v) {
        let kod = v.as_ref().map(|x| teb::metin(x, "errorCode")).unwrap_or_default();
        return (if kod == KESINLESMEMIS_KODU { "reddedildi" } else { "hata" }, n);
    }
    let v = v.as_ref().expect("sayfa_gecersiz None ise yanıt var");
    let sd = &v["sorguSonucDVO"];
    match tur {
        "banka" => {
            if banka_satirlari(v).is_empty() {
                ("yok", String::new())
            } else {
                ("var", String::new())
            }
        }
        // EGM: UYAP araç bulsa da sorguSonucu false döndürüyor; liste esas.
        "arac" => {
            if crate::sorgu_varlik::araclar(v).0.is_empty() {
                ("yok", String::new())
            } else {
                ("var", String::new())
            }
        }
        "icra_dosyasi" => {
            if icra_dosyasi_satirlari(v).is_empty() {
                ("yok", String::new())
            } else {
                ("var", String::new())
            }
        }
        "mernis" => {
            if crate::icra_mernis::mernis_adresi(v).is_some() {
                ("var", String::new())
            } else {
                ("yok", "MERNİS adresi gelmedi".into())
            }
        }
        "firma" => {
            if firma_satirlari(v).is_empty() {
                ("yok", String::new())
            } else {
                ("var", String::new())
            }
        }
        // Posta çeki: kayıt yoksa sonuç alanı hiç gelmez; satırın hesap bilgileri boş da olabilir (yine kayıttır).
        "posta_ceki" => {
            if posta_satirlari(v).is_empty() {
                ("yok", String::new())
            } else {
                ("var", String::new())
            }
        }
        "sgk_haciz" => {
            if crate::sorgu_sgk::haciz_satirlari(v).is_empty() {
                ("yok", String::new())
            } else {
                ("var", String::new())
            }
        }
        // TAKBİS: kayıt yoksa liste yerine düz metin ("Kişiye ait taşınmaz kaydı yok.") ve hasError true.
        "tapu" => {
            if crate::sorgu_varlik::tasinmazlar(v).is_empty() {
                ("yok", sd.as_str().unwrap_or("").to_string())
            } else {
                ("var", String::new())
            }
        }
        _ => match sd {
            Value::Null => ("yok", String::new()),
            Value::Array(a) if a.is_empty() => ("yok", String::new()),
            Value::String(s) if v["hasError"].as_bool() == Some(true) => ("yok", s.clone()),
            _ => ("var", String::new()),
        },
    }
}

/// Saklanacak yanıt: borçlu / dosya özeti / sorgulayan çıkarılır (başka tablolarda var, kişisel veri çoğalmasın),
/// logolar (banka başına ~4,5 KB PNG) ayıklanır.
pub fn sonuc_temizle(v: &Value) -> Value {
    fn logosuz(v: &Value) -> Value {
        match v {
            Value::Object(o) => Value::Object(o.iter().filter(|(k, _)| k.as_str() != "logo").map(|(k, x)| (k.clone(), logosuz(x))).collect()),
            Value::Array(a) => Value::Array(a.iter().map(logosuz).collect()),
            x => x.clone(),
        }
    }
    let mut v = logosuz(v);
    if let Some(o) = v.as_object_mut() {
        for k in ["borcluBilgileri", "dosyaOzetDVO", "sorgulayanBilgileri"] {
            o.remove(k);
        }
    }
    v
}

/// Banka sorgusundaki bankalar: (ad, EFT kodu). Eski biçimde ad `bankaUnvan` alanında olabilir.
pub fn banka_satirlari(v: &Value) -> Vec<(String, Option<i32>)> {
    v["sorguSonucDVO"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|b| {
            let ad = [teb::metin(b, "bankaAdi"), teb::metin(b, "bankaUnvan")].into_iter().map(|s| s.trim().to_string()).find(|s| !s.is_empty())?;
            let eft = b["eftKodu"].as_i64().or_else(|| b["eftKodu"].as_str().and_then(|s| s.trim().parse().ok())).and_then(|n| i32::try_from(n).ok());
            Some((ad, eft))
        })
        .collect()
}

/// Banka adının karşılaştırma kelimeleri: kısaltmalar açılır (T.C., T.A.Ş., T.A.O., A.Ş.), şirket türü ve "genel
/// müdürlüğü" gibi gürültü kelimeleri atılır.
pub fn banka_kelimeleri(ad: &str) -> Vec<String> {
    let mut s = format!(" {} ", ad.replace('i', "İ").replace('ı', "I").to_uppercase());
    for (k, v) in [("T.C.", " TÜRKİYE CUMHURİYETİ "), ("T. C.", " TÜRKİYE CUMHURİYETİ "), ("T.A.Ş.", " TÜRK ANONİM ŞİRKETİ "),
                   ("T.A.O.", " TÜRK ANONİM ORTAKLIĞI "), ("A.Ş.", " ANONİM ŞİRKETİ "), ("A. Ş.", " ANONİM ŞİRKETİ ")] {
        s = s.replace(k, v);
    }
    const GURULTU: &[&str] = &["ANONİM", "ŞİRKETİ", "TÜRK", "ORTAKLIĞI", "GENEL", "MÜDÜRLÜĞÜ"];
    s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !GURULTU.contains(w)).map(str::to_string).collect()
}

/// Sorgudaki banka adını UYAP banka listesine eşler: kelimeler tam aynı olan tek aday; yoksa biri ötekinin başı olan
/// tek aday. Birden çok aday ya da hiç aday yoksa None (kullanıcı seçer).
pub fn banka_esle(ad: &str, liste: &[(i64, String)]) -> Option<i64> {
    let k = banka_kelimeleri(ad);
    if k.is_empty() {
        return None;
    }
    let kelimeli: Vec<(i64, Vec<String>)> = liste.iter().map(|(id, a)| (*id, banka_kelimeleri(a))).collect();
    let tam: Vec<i64> = kelimeli.iter().filter(|(_, w)| *w == k).map(|(id, _)| *id).collect();
    if tam.len() == 1 {
        return Some(tam[0]);
    }
    if !tam.is_empty() {
        return None;
    }
    let bas: Vec<i64> = kelimeli.iter().filter(|(_, w)| !w.is_empty() && (w.starts_with(&k) || k.starts_with(w))).map(|(id, _)| *id).collect();
    (bas.len() == 1).then(|| bas[0])
}

// ── Veritabanı ──────────────────────────────────────────────────────────────────────────────────

/// Takibi itirazlı / durdurulmuş borçlunun sorgusu atlanırken yazılan neden (sorgu sırasında da görünür).
pub const DURMUS_NEDENI: &str = "takip itirazlı ya da durdurulmuş";

/// Kurum borçluda yapılan SGK alt sorguları.
pub const KURUM_SGK_ALT: &[&str] = &["isyeri"];

/// Borçluya göre SGK alt sorguları: kurumda yalnız [`KURUM_SGK_ALT`], kişide istenenlerin hepsi.
pub fn sgk_alt_borcluya(istenen: &[String], kurum: bool) -> Vec<String> {
    istenen.iter().filter(|k| !kurum || KURUM_SGK_ALT.contains(&k.as_str())).cloned().collect()
}

/// Sorguya aday borçlu: veritabanındaki kayıt + işlem durumu.
#[derive(Debug, Clone)]
pub struct Aday {
    pub borclu: BizimBorclu,
    pub islem: String,
    /// Tüzel kişi (kurum) borçlu.
    pub kurum: bool,
    /// Programdaki kesinleşme durumu (`dosya_taraf.kesinlesme_durumu`).
    pub kesinlesme: String,
    /// Kayıtlı UYAP kimliği; yalnız kesinleşmesi UYAP'tan yakın zamanda okunmuş borçluda dolu ([`kayitli_kimlik_sql`]).
    pub kayitli_kimlik: Option<i64>,
}

/// Dosyanın işlem durumu ve istenen borçlular (dosyanın borçlusu olmayanlar düşer).
pub fn adaylar<C: GenericClient>(c: &mut C, dosya: i64, istenen: &[i64]) -> Result<(String, Vec<Aday>), String> {
    let islem: String = c
        .query_opt("SELECT islem_durumu FROM dosya WHERE id = $1 AND yargi_turu = 2", &[&dosya])
        .map_err(hata)?
        .ok_or("Dosya veritabanında yok ya da icra dosyası değil.")?
        .get(0);
    let ad = crate::icra_api::ad_sql("t");
    let kayitli = kayitli_kimlik_sql("x");
    let adaylar = c
        .query(
            &format!(
                "SELECT x.id, {ad}, t.tckn, NULLIF(t.vergi_no, ''), t.mersis_no, x.islem_durumu, t.tur = 'tuzel', x.kesinlesme_durumu,
                        CASE WHEN {kayitli} THEN x.uyap_kisi_kurum_id END
                   FROM unnest($2::bigint[]) WITH ORDINALITY AS s(id, n)
                   JOIN dosya_taraf x ON x.id = s.id JOIN taraf t ON t.id = x.taraf_id
                  WHERE x.dosya_id = $1 AND x.rol = 'borclu' AND x.uyapta_gorulmedi IS NULL ORDER BY s.n"
            ),
            &[&dosya, &istenen],
        )
        .map_err(hata)?
        .iter()
        .map(|s| Aday {
            borclu: BizimBorclu { bag: s.get(0), ad: s.get(1), kimlikler: crate::icra_kesinlestirme::kimlik_listesi(s.get(2), s.get(3), s.get(4)) },
            islem: s.get(5),
            kurum: s.get(6),
            kesinlesme: s.get(7),
            kayitli_kimlik: s.get(8),
        })
        .collect();
    Ok((islem, adaylar))
}

/// Borçlu bugün bu türde (sonuçlu ya da sonuçsuz; hata hariç) sorgulandı mı.
pub fn bugun_sorgulandi<C: GenericClient>(c: &mut C, bag: i64, tur: &str) -> Result<bool, String> {
    Ok(c.query_one(
        "SELECT EXISTS (SELECT 1 FROM borclu_sorgu WHERE borclu_id = $1 AND sorgu_turu = $2 AND durum IN ('var', 'yok')
                         AND sorgulama_zamani >= date_trunc('day', now()))",
        &[&bag, &tur],
    )
    .map_err(hata)?
    .get(0))
}

/// Kesinleşmiş borçlu listesinden borçluların UYAP kimliklerini yazar; eşleşen borçlu → kisiKurumId.
pub fn uyap_kimliklerini_yaz<C: GenericClient>(c: &mut C, adaylar: &[Aday], liste: &[Value]) -> Result<HashMap<i64, i64>, String> {
    let mut out = HashMap::new();
    for a in adaylar {
        let Some(id) = liste.iter().filter(|r| r.is_object() && eslesir(&a.borclu, r)).find_map(kisi_kurum_id) else { continue };
        c.execute("UPDATE dosya_taraf SET uyap_kisi_kurum_id = $2 WHERE id = $1", &[&a.borclu.bag, &id]).map_err(hata)?;
        out.insert(a.borclu.bag, id);
    }
    Ok(out)
}

/// Dosyanın kesinleşen borçlu listesini UYAP'tan okur (1 istek); kesinleşmeyi (Kesinleştirme sekmesindeki değer) ve
/// borçluların UYAP kimliklerini yazar. Döner: adayların kimlikleri (listede olmayan adayın takibi kesinleşmemiştir)
/// ya da listenin okunamama nedeni.
async fn kesinlesenleri_oku<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, adaylar: &[Aday]) -> Result<Result<HashMap<i64, i64>, String>, String> {
    let liste = match dosya_istegi_at(t, u, crate::icra_kesinlestirme::KESINLESEN_LISTESI, dosya, uyap_id, json!({})).await? {
        Some(Value::Array(l)) => l,
        v => return Ok(Err(crate::icra_kesinlestirme::neden(&v))),
    };
    let bugun = chrono::Local::now().date_naive();
    let adaylar = adaylar.to_vec();
    let kimlikler = vt(move |c| {
        crate::icra_kesinlestirme::uyap_kesinlesmesini_yaz(c, dosya, &liste, bugun)?;
        uyap_kimliklerini_yaz(c, &adaylar, &liste)
    })
    .await?;
    Ok(Ok(kimlikler))
}

/// Güncelleme değişikliği (1.12.2026, `icra_degisiklik`): sorgu sonucu bir öncekinden farklıysa (kayıt var ↔ yok) ya
/// da ilk sorguda kayıt bulunduysa durum geçmişine yazılır. Hata / ret sonuçları değişiklik sayılmaz.
fn sorgu_degisikligi<C: GenericClient>(c: &mut C, dosya: i64, bag: i64, tur: &str, durum: &str) -> Result<(), String> {
    if durum != "var" && durum != "yok" {
        return Ok(());
    }
    let onceki: Option<String> = c
        .query_opt(
            "SELECT durum FROM borclu_sorgu WHERE borclu_id = $1 AND dosya_id = $2 AND sorgu_turu = $3 AND durum IN ('var', 'yok')
              ORDER BY sorgulama_zamani DESC, id DESC LIMIT 1",
            &[&bag, &dosya, &tur],
        )
        .map_err(hata)?
        .map(|s| s.get(0));
    let metin = |d: &str| if d == "var" { "Kayıt var" } else { "Kayıt yok" };
    let eski = match onceki.as_deref() {
        Some(o) if o == durum => return Ok(()),
        Some(o) => metin(o),
        None if durum == "var" => "İlk sorgu",
        None => return Ok(()),
    };
    let tur_adi = crate::icra_sorgu_liste::TURLER.iter().find(|t| t.0 == tur).map(|t| t.1).unwrap_or(tur);
    crate::icra_degisiklik::yaz(c, dosya, Some(bag), crate::icra_veri::OlayTur::Sorgu, eski, metin(durum), tur_adi)
}

/// Bir sorgu kaydı (üst kayıt + türün tablosu). Döner: sorgu kimliği.
#[allow(clippy::too_many_arguments)]
pub fn sorgu_kaydet<C: GenericClient>(
    c: &mut C,
    dosya: i64,
    bag: i64,
    tur: &str,
    durum: &str,
    hata_metni: &str,
    kalan: (Option<i64>, Option<i64>),
    ham: &Option<Value>,
    ayrinti: &Ayrinti,
) -> Result<i64, String> {
    let sonuc = ham.as_ref().map(sonuc_temizle);
    let sorgu_tarihi = ham.as_ref().map(|v| teb::metin(v, "sorguTarihi")).unwrap_or_default();
    let (once, sonra) = (kalan.0.and_then(|n| i32::try_from(n).ok()), kalan.1.and_then(|n| i32::try_from(n).ok()));
    sorgu_degisikligi(c, dosya, bag, tur, durum)?;
    let mut tx = c.transaction().map_err(hata)?;
    let id: i64 = tx
        .query_one(
            "INSERT INTO borclu_sorgu (dosya_id, borclu_id, sorgu_turu, sorgu_tarihi, sorgulama_zamani, sorgu_sonucu, has_error,
                                       has_data, sonuc, durum, hata_metni, kalan_once, kalan_sonra)
             VALUES ($1, $2, $3, $4, now(), $5, $6, $7, $8, $9, $10, $11, $12) RETURNING id",
            &[&dosya, &bag, &tur, &crate::icra_veri::kirp(&sorgu_tarihi, 40), &ham.as_ref().and_then(|v| v["sorguSonucu"].as_bool()),
              &ham.as_ref().and_then(|v| v["hasError"].as_bool()).unwrap_or(false), &(durum == "var"), &sonuc, &durum,
              &crate::icra_veri::kirp(hata_metni, 1000), &once, &sonra],
        )
        .map_err(hata)?
        .get(0);
    if tur == "banka" {
        if let Some(v) = ham {
            for (sira, (ad, eft)) in banka_satirlari(v).into_iter().enumerate() {
                let ad = crate::icra_veri::kirp(&ad, 300);
                tx.execute(
                    "INSERT INTO sorgu_banka (sorgu_id, sira, banka_adi, eft_kodu) VALUES ($1, $2, $3, $4)",
                    &[&id, &(sira as i32), &ad, &eft],
                )
                .map_err(hata)?;
                if let Some(eft) = eft {
                    tx.execute(
                        "INSERT INTO banka_rehberi (eft_kodu, sorgu_adi) VALUES ($1, $2)
                         ON CONFLICT (eft_kodu) DO UPDATE SET sorgu_adi = EXCLUDED.sorgu_adi",
                        &[&eft, &ad],
                    )
                    .map_err(hata)?;
                }
            }
        }
    }
    tx.commit().map_err(hata)?;
    if tur == "banka" {
        rehberi_esle(c)?;
    }
    match ayrinti {
        Ayrinti::Yok => {}
        Ayrinti::Arac(a) => {
            let b = crate::sorgu_varlik::baglam_oku(c, dosya)?;
            crate::sorgu_varlik::arac_yaz(c, id, a, &b)?;
        }
        Ayrinti::Tapu(t) => {
            let b = crate::sorgu_varlik::baglam_oku(c, dosya)?;
            crate::sorgu_varlik::tapu_yaz(c, id, t, &b)?;
        }
        Ayrinti::Sgk(a) => crate::sorgu_sgk::sgk_yaz(c, id, bag, a)?,
    }
    if tur == "sgk_haciz" {
        if let Some(v) = ham {
            crate::sorgu_sgk::sgk_haciz_yaz(c, id, v)?;
        }
    }
    if tur == "posta_ceki" {
        if let Some(v) = ham {
            posta_yaz(c, id, v)?;
        }
    }
    if tur == "firma" {
        if let Some(v) = ham {
            firma_yaz(c, id, bag, v)?;
        }
    }
    if tur == "mernis" {
        if let Some(v) = ham {
            mernis_kaydi_yaz(c, id, bag, v)?;
        }
    }
    if tur == "icra_dosyasi" {
        if let Some(v) = ham {
            icra_dosyasi_yaz(c, id, bag, v)?;
        }
    }
    Ok(id)
}

// ── İcra Dosyası (borçlunun alacaklı olduğu dosyalar) ──────────────────────────────────────────

/// İcra Dosyası satırları (`sorguSonucDVO`: liste ya da tek nesne).
pub fn icra_dosyasi_satirlari(v: &Value) -> Vec<Value> {
    match &v["sorguSonucDVO"] {
        Value::Array(a) => a.iter().filter(|x| x.is_object()).cloned().collect(),
        x @ Value::Object(_) if x.get("dosyaNo").is_some() => vec![x.clone()],
        _ => Vec::new(),
    }
}

/// Dosyada alacaklı vekili miyiz: Some(true/false) işaretlerden; hiç işaret yoksa None (bilinmiyor: sorgu gider, UYAP
/// reddederse hak düşmez).
pub fn alacakli_vekili_mi<C: GenericClient>(c: &mut C, dosya: i64) -> Result<Option<bool>, String> {
    let r = c
        .query_one(
            "SELECT count(*), COALESCE(bool_or(rol = 'alacakli'), false) FROM dosya_taraf
              WHERE dosya_id = $1 AND bizim_vekil AND uyapta_gorulmedi IS NULL",
            &[&dosya],
        )
        .map_err(hata)?;
    Ok((r.get::<_, i64>(0) > 0).then(|| r.get(1)))
}

pub fn icra_dosyasi_yaz<C: GenericClient>(c: &mut C, sorgu: i64, bag: i64, v: &Value) -> Result<(), String> {
    let kirp = crate::icra_veri::kirp;
    let m = |r: &Value, a: &str| teb::metin(r, a).split_whitespace().collect::<Vec<_>>().join(" ");
    let taraf: i64 = c.query_one("SELECT taraf_id FROM dosya_taraf WHERE id = $1", &[&bag]).map_err(hata)?.get(0);
    let il = v["_il"].as_i64().and_then(|n| i32::try_from(n).ok());
    for (i, r) in icra_dosyasi_satirlari(v).iter().enumerate() {
        let acilis = crate::sorgu_varlik::an_coz(&m(r, "dosyaAcilisTarihiStr"));
        let (birim, no) = (m(r, "birimAdi"), m(r, "dosyaNo"));
        c.execute(
            "INSERT INTO sorgu_icra_dosyasi (sorgu_id, sira, birim_adi, dosya_no, uyap_dosya_id, dosya_tur_kodu, dosya_tur, durum, acilis, takip_turu,
                takip_yolu, takip_sekli, taraf_rolu, guncel_kisi_kurum_id, dayanak_belge_zorunlu, il)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9::timestamp, $10, $11, $12, $13, $14, $15, $16)",
            &[&sorgu, &(i as i32), &kirp(&birim, 300), &kirp(&no, 60), &kirp(&m(r, "dosyaId"), 255),
              &r["dosyaTurKodu"].as_i64().and_then(|n| i32::try_from(n).ok()), &kirp(&m(r, "dosyaTurKoduAciklama"), 60),
              &kirp(&m(r, "dosyaDurumuAciklama"), 60), &acilis, &kirp(&m(r, "takipTurAciklamasi"), 100), &kirp(&m(r, "takipYoluAciklamasi"), 200),
              &m(r, "takipSekliciklamasi"), &kirp(&m(r, "tarafRolu"), 60), &r["guncelKisiKurumId"].as_i64(), &r["dayanakBelgeZorunlumu"].as_bool(), &il],
        )
        .map_err(hata)?;
        if !birim.is_empty() && !no.is_empty() {
            c.execute(
                "INSERT INTO borclu_alacakli_dosya (taraf_id, birim_adi, dosya_no, dosya_tur, durum, acilis, takip_turu, takip_yolu, son_sorgu_id)
                 VALUES ($1, $2, $3, $4, $5, $6::timestamp, $7, $8, $9)
                 ON CONFLICT ON CONSTRAINT uq_borclu_alacakli_dosya DO UPDATE SET dosya_tur = EXCLUDED.dosya_tur, durum = EXCLUDED.durum,
                     acilis = COALESCE(EXCLUDED.acilis, borclu_alacakli_dosya.acilis), takip_turu = EXCLUDED.takip_turu,
                     takip_yolu = EXCLUDED.takip_yolu, son_gorulme = now(), son_sorgu_id = EXCLUDED.son_sorgu_id",
                &[&taraf, &kirp(&birim, 300), &kirp(&no, 60), &kirp(&m(r, "dosyaTurKoduAciklama"), 60), &kirp(&m(r, "dosyaDurumuAciklama"), 60),
                  &acilis, &kirp(&m(r, "takipTurAciklamasi"), 100), &kirp(&m(r, "takipYoluAciklamasi"), 200), &sorgu],
            )
            .map_err(hata)?;
        }
    }
    Ok(())
}

pub fn icra_dosyasi_sonuclari<C: GenericClient>(c: &mut C, sorgu: i64) -> Result<Value, String> {
    Ok(Value::Array(
        c.query(
            "SELECT birim_adi, dosya_no, dosya_tur, durum, to_char(acilis, 'DD.MM.YYYY'), takip_turu, takip_yolu, dayanak_belge_zorunlu, il
               FROM sorgu_icra_dosyasi WHERE sorgu_id = $1 ORDER BY sira",
            &[&sorgu],
        )
        .map_err(hata)?
        .iter()
        .map(|r| json!({"birim": r.get::<_, String>(0), "dosya_no": r.get::<_, String>(1), "tur": r.get::<_, String>(2), "durum": r.get::<_, String>(3),
                        "acilis": r.get::<_, Option<String>>(4), "takip_turu": r.get::<_, String>(5), "takip_yolu": r.get::<_, String>(6),
                        "dayanak_belge": r.get::<_, Option<bool>>(7), "il": r.get::<_, Option<i32>>(8)}))
        .collect(),
    ))
}

/// Borçlunun (kişi; bütün dosyalarda) alacaklı olduğu dosyalar.
pub fn borclu_alacakli_dosyalari<C: GenericClient>(c: &mut C, bag: i64) -> Result<Value, String> {
    Ok(Value::Array(
        c.query(
            "SELECT a.birim_adi, a.dosya_no, a.dosya_tur, a.durum, to_char(a.acilis, 'DD.MM.YYYY'), a.takip_yolu, to_char(a.son_gorulme, 'DD.MM.YYYY')
               FROM dosya_taraf x JOIN borclu_alacakli_dosya a ON a.taraf_id = x.taraf_id
              WHERE x.id = $1 ORDER BY a.son_gorulme DESC, a.acilis DESC NULLS LAST",
            &[&bag],
        )
        .map_err(hata)?
        .iter()
        .map(|r| json!({"birim": r.get::<_, String>(0), "dosya_no": r.get::<_, String>(1), "tur": r.get::<_, String>(2), "durum": r.get::<_, String>(3),
                        "acilis": r.get::<_, Option<String>>(4), "takip_yolu": r.get::<_, String>(5), "son_gorulme": r.get::<_, Option<String>>(6)}))
        .collect(),
    ))
}

// ── MERNİS (sorgu düğmesi; 21/2 akışı `icra_mernis`) ──────────────────────────────────────────

/// MERNİS sonucunu geçmişe (`sorgu_mernis`) ve borçlunun güncel adresine (`borclu_mernis`) yazar. 21/2 karşılaştırmasının
/// sonucu (kategori, zarf adresi, açıklama) korunur: yalnız adres alanları ve zaman güncellenir.
pub fn mernis_kaydi_yaz<C: GenericClient>(c: &mut C, sorgu: i64, bag: i64, v: &Value) -> Result<(), String> {
    let Some(a) = crate::icra_mernis::mernis_adresi(v) else { return Ok(()) };
    let adres_ham = v.pointer("/sorguSonucDVO/mernisAdres/adresler/0").cloned();
    c.execute(
        "INSERT INTO sorgu_mernis (sorgu_id, adres, mahalle, sokak, dis_no, ic_no, ilce, il, adres_ham) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        &[&sorgu, &a.ham, &a.mahalle, &a.sokak, &a.dis_no, &a.ic_no, &a.ilce, &a.il, &adres_ham],
    )
    .map_err(hata)?;
    let ham = sonuc_temizle(v);
    c.execute(
        "INSERT INTO borclu_mernis (dosyataraf_id, adres, mahalle, sokak, dis_no, ic_no, ilce, il, ham_yanit, zaman)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, now())
         ON CONFLICT (dosyataraf_id) DO UPDATE SET adres = EXCLUDED.adres, mahalle = EXCLUDED.mahalle, sokak = EXCLUDED.sokak,
             dis_no = EXCLUDED.dis_no, ic_no = EXCLUDED.ic_no, ilce = EXCLUDED.ilce, il = EXCLUDED.il, ham_yanit = EXCLUDED.ham_yanit, zaman = now()",
        &[&bag, &a.ham, &a.mahalle, &a.sokak, &a.dis_no, &a.ic_no, &a.ilce, &a.il, &ham],
    )
    .map_err(hata)?;
    Ok(())
}

// ── Firma ───────────────────────────────────────────────────────────────────────────────────────

/// Firma satırları (`sorguSonucDVO.data.liste`; her rol ayrı satır).
pub fn firma_satirlari(v: &Value) -> Vec<Value> {
    v["sorguSonucDVO"]["data"]["liste"].as_array().into_iter().flatten().filter(|x| x.is_object()).cloned().collect()
}

/// Firma sorgusu özeti: (şirket sayısı, ortak olunan şirket sayısı) — şirketler MERSİS (yoksa unvan) ile gruplanır.
pub fn firma_ozeti(satirlar: &[Value]) -> (usize, usize) {
    let anahtar = |r: &Value| {
        let m = teb::metin(r, "mersisNo");
        if m.trim().is_empty() { crate::icra_dosyalar::ad_anahtari(&teb::metin(r, "firmaUnvani")) } else { m.trim().to_string() }
    };
    let sirketler: std::collections::HashSet<String> = satirlar.iter().map(anahtar).collect();
    let ortak: std::collections::HashSet<String> =
        satirlar.iter().filter(|r| teb::metin(r, "tur").trim().eq_ignore_ascii_case("ORTAK")).map(anahtar).collect();
    (sirketler.len(), ortak.len())
}

pub fn firma_yaz<C: GenericClient>(c: &mut C, sorgu: i64, bag: i64, v: &Value) -> Result<(), String> {
    let kirp = crate::icra_veri::kirp;
    let m = |r: &Value, a: &str| teb::metin(r, a).split_whitespace().collect::<Vec<_>>().join(" ");
    let gun = |r: &Value, a: &str| crate::sorgu_varlik::an_coz(&m(r, a)).map(|x| x.date());
    let taraf: i64 = c.query_one("SELECT taraf_id FROM dosya_taraf WHERE id = $1", &[&bag]).map_err(hata)?.get(0);
    for (i, r) in firma_satirlari(v).iter().enumerate() {
        let (unvan, mersis) = (m(r, "firmaUnvani"), m(r, "mersisNo"));
        let anahtar = if !mersis.is_empty() {
            format!("mersis:{mersis}")
        } else if !unvan.is_empty() {
            format!("ad:{}", crate::icra_dosyalar::ad_anahtari(&unvan))
        } else {
            String::new()
        };
        let sirket: Option<i64> = if anahtar.is_empty() {
            None
        } else {
            Some(
                c.query_one(
                    "INSERT INTO sirket (anahtar, unvan, mersis_no, tescil_durumu, merkez_sube) VALUES ($1, $2, $3, $4, $5)
                     ON CONFLICT (anahtar) DO UPDATE SET
                         unvan = CASE WHEN EXCLUDED.unvan <> '' THEN EXCLUDED.unvan ELSE sirket.unvan END,
                         tescil_durumu = CASE WHEN EXCLUDED.tescil_durumu <> '' THEN EXCLUDED.tescil_durumu ELSE sirket.tescil_durumu END,
                         merkez_sube = CASE WHEN EXCLUDED.merkez_sube <> '' THEN EXCLUDED.merkez_sube ELSE sirket.merkez_sube END,
                         son_gorulme = now()
                     RETURNING id",
                    &[&kirp(&anahtar, 520), &kirp(&unvan, 500), &kirp(&mersis, 20), &kirp(&m(r, "tescilDurumu"), 60), &kirp(&m(r, "merkezSube"), 40)],
                )
                .map_err(hata)?
                .get(0),
            )
        };
        c.execute(
            "INSERT INTO sorgu_firma (sorgu_id, sira, firma_unvani, mersis_no, ortaklik_turu, tur, aktif_pasif, tescil_durumu, merkez_sube, tckn, adi,
                soyadi, pasaport_no, baslangic, bitis, yetki_suresi, sirket_id)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17)",
            &[&sorgu, &(i as i32), &kirp(&unvan, 500), &kirp(&mersis, 20), &kirp(&m(r, "ortaklikTuru"), 100), &kirp(&m(r, "tur"), 40),
              &kirp(&m(r, "aktifPasif"), 20), &kirp(&m(r, "tescilDurumu"), 60), &kirp(&m(r, "merkezSube"), 40), &kirp(&m(r, "tCKimlikNo"), 20),
              &kirp(&m(r, "adi"), 120), &kirp(&m(r, "soyadi"), 120), &kirp(&m(r, "pasaportNo"), 40), &gun(r, "baslangicTarihi"), &gun(r, "bitisTarihi"),
              &kirp(&m(r, "yetkiSuresi"), 200), &sirket],
        )
        .map_err(hata)?;
        if let Some(sirket) = sirket {
            let rol = m(r, "tur").to_uppercase();
            c.execute(
                "INSERT INTO borclu_sirket (taraf_id, sirket_id, rol, ortaklik_turu, aktif_pasif, baslangic, bitis, yetki_suresi, son_sorgu_id)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                 ON CONFLICT ON CONSTRAINT uq_borclu_sirket DO UPDATE SET
                     ortaklik_turu = EXCLUDED.ortaklik_turu, aktif_pasif = EXCLUDED.aktif_pasif,
                     baslangic = COALESCE(EXCLUDED.baslangic, borclu_sirket.baslangic), bitis = EXCLUDED.bitis,
                     yetki_suresi = EXCLUDED.yetki_suresi, son_gorulme = now(), son_sorgu_id = EXCLUDED.son_sorgu_id",
                &[&taraf, &sirket, &kirp(if rol.is_empty() { "BELİRSİZ" } else { &rol }, 40), &kirp(&m(r, "ortaklikTuru"), 100),
                  &kirp(&m(r, "aktifPasif"), 20), &gun(r, "baslangicTarihi"), &gun(r, "bitisTarihi"), &kirp(&m(r, "yetkiSuresi"), 200), &sorgu],
            )
            .map_err(hata)?;
        }
    }
    Ok(())
}

/// Bir firma sorgusunun sonucu, şirket başına gruplanmış: {unvan, mersis, tescil, roller: [{tur, ortaklik_turu, aktif, baslangic, bitis, yetki}]}.
pub fn firma_sonuclari<C: GenericClient>(c: &mut C, sorgu: i64) -> Result<Value, String> {
    let mut out: Vec<Value> = Vec::new();
    for r in c
        .query(
            "SELECT COALESCE(sirket_id::text, mersis_no || firma_unvani), firma_unvani, mersis_no, tescil_durumu, merkez_sube, tur, ortaklik_turu,
                    aktif_pasif, to_char(baslangic, 'DD.MM.YYYY'), to_char(bitis, 'DD.MM.YYYY'), yetki_suresi
               FROM sorgu_firma WHERE sorgu_id = $1 ORDER BY sira",
            &[&sorgu],
        )
        .map_err(hata)?
    {
        let anahtar: String = r.get(0);
        let rol = json!({"tur": r.get::<_, String>(5), "ortaklik_turu": r.get::<_, String>(6), "aktif": r.get::<_, String>(7),
                         "baslangic": r.get::<_, Option<String>>(8), "bitis": r.get::<_, Option<String>>(9), "yetki": r.get::<_, String>(10)});
        match out.iter_mut().find(|x| x["anahtar"] == anahtar.as_str()) {
            Some(x) => x["roller"].as_array_mut().expect("dizi").push(rol),
            None => out.push(json!({"anahtar": anahtar, "unvan": r.get::<_, String>(1), "mersis": r.get::<_, String>(2), "tescil": r.get::<_, String>(3),
                                    "merkez_sube": r.get::<_, String>(4), "roller": [rol]})),
        }
    }
    Ok(Value::Array(out))
}

/// Borçlunun (kişi; bütün dosyalarda) şirketleri ve rolleri.
pub fn borclu_sirketleri<C: GenericClient>(c: &mut C, bag: i64) -> Result<Value, String> {
    Ok(Value::Array(
        c.query(
            "SELECT s.unvan, s.mersis_no, string_agg(bs.rol || CASE WHEN bs.ortaklik_turu <> '' THEN ' (' || bs.ortaklik_turu || ')' ELSE '' END, ', '
                                               ORDER BY bs.rol),
                    to_char(min(bs.baslangic), 'DD.MM.YYYY'), to_char(max(bs.son_gorulme), 'DD.MM.YYYY'), bool_or(bs.rol = 'ORTAK'),
                    bool_and(bs.bitis IS NULL)
               FROM dosya_taraf x JOIN borclu_sirket bs ON bs.taraf_id = x.taraf_id JOIN sirket s ON s.id = bs.sirket_id
              WHERE x.id = $1 GROUP BY s.id, s.unvan, s.mersis_no ORDER BY max(bs.son_gorulme) DESC",
            &[&bag],
        )
        .map_err(hata)?
        .iter()
        .map(|r| json!({"unvan": r.get::<_, String>(0), "mersis": r.get::<_, String>(1), "roller": r.get::<_, Option<String>>(2),
                        "baslangic": r.get::<_, Option<String>>(3), "son_gorulme": r.get::<_, Option<String>>(4), "ortak": r.get::<_, Option<bool>>(5),
                        "devam": r.get::<_, Option<bool>>(6)}))
        .collect(),
    ))
}

// ── Posta çeki ──────────────────────────────────────────────────────────────────────────────────

/// Posta çeki satırları.
pub fn posta_satirlari(v: &Value) -> Vec<Value> {
    v["sorguSonucDVO"].as_array().into_iter().flatten().filter(|x| x.is_object()).cloned().collect()
}

/// Posta çeki tarihleri sayı (19790808) ya da metin gelir; 0 boştur.
fn posta_gunu(v: &Value) -> Option<chrono::NaiveDate> {
    let s = match v {
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.trim().to_string(),
        _ => return None,
    };
    if s.is_empty() || s == "0" {
        return None;
    }
    if s.len() == 8 && s.chars().all(|c| c.is_ascii_digit()) {
        return chrono::NaiveDate::parse_from_str(&s, "%Y%m%d").ok();
    }
    crate::sorgu_varlik::an_coz(&s).map(|a| a.date())
}

fn posta_tutar(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().replace(',', ".").parse().ok()))
}

/// Satırın hesap bilgisi boş mu (şube yok, bakiye 0, haciz yok): UYAP "kayıt var" der ama içerik yoktur.
pub fn posta_bos_mu(r: &Value) -> bool {
    teb::metin(r, "hesapSubeAd").trim().is_empty()
        && posta_tutar(&r["hesapBakiye"]).unwrap_or(0.0) <= 0.0
        && teb::metin(r, "hacizKoyan").trim().is_empty()
        && posta_tutar(&r["hacizTutar"]).unwrap_or(0.0) <= 0.0
}

pub fn posta_yaz<C: GenericClient>(c: &mut C, sorgu: i64, v: &Value) -> Result<(), String> {
    let m = |r: &Value, a: &str| match &r[a] {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) if n.as_f64() != Some(0.0) => n.to_string(),
        _ => String::new(),
    };
    for (i, r) in posta_satirlari(v).iter().enumerate() {
        let para = |a: &str| posta_tutar(&r[a]).filter(|x| *x > 0.0).map(|x| format!("{x:.2}"));
        c.execute(
            "INSERT INTO sorgu_posta_ceki (sorgu_id, sira, kimlik_no, vergi_no, unvan, ad, soyad, baba_ad, ana_ad, dogum_tarihi, hesap_sube, hesap_bakiye,
                haciz_koyan, haciz_tarihi, haciz_tutar, hesap_bilgisi_bos)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12::text::numeric, $13, $14, $15::text::numeric, $16)",
            &[&sorgu, &(i as i32), &crate::icra_veri::kirp(&m(r, "kimlikNo"), 20), &crate::icra_veri::kirp(&m(r, "vergiNo"), 20),
              &crate::icra_veri::kirp(&m(r, "unvan"), 400), &crate::icra_veri::kirp(&m(r, "ad"), 120), &crate::icra_veri::kirp(&m(r, "soyad"), 120),
              &crate::icra_veri::kirp(&m(r, "babaAd"), 120), &crate::icra_veri::kirp(&m(r, "anaAd"), 120), &posta_gunu(&r["dogumTarih"]),
              &crate::icra_veri::kirp(&m(r, "hesapSubeAd"), 200), &posta_tutar(&r["hesapBakiye"]).map(|x| format!("{x:.2}")), &crate::icra_veri::kirp(&m(r, "hacizKoyan"), 400),
              &posta_gunu(&r["hacizTarih"]), &para("hacizTutar"), &posta_bos_mu(r)],
        )
        .map_err(hata)?;
    }
    Ok(())
}

pub fn posta_sonuclari<C: GenericClient>(c: &mut C, sorgu: i64) -> Result<Value, String> {
    Ok(Value::Array(
        c.query(
            "SELECT hesap_sube, hesap_bakiye::float8, haciz_koyan, to_char(haciz_tarihi, 'DD.MM.YYYY'), haciz_tutar::float8, hesap_bilgisi_bos
               FROM sorgu_posta_ceki WHERE sorgu_id = $1 ORDER BY sira",
            &[&sorgu],
        )
        .map_err(hata)?
        .iter()
        .map(|s| json!({"sube": s.get::<_, String>(0), "bakiye": s.get::<_, Option<f64>>(1), "haciz_koyan": s.get::<_, String>(2),
                        "haciz_tarihi": s.get::<_, Option<String>>(3), "haciz_tutar": s.get::<_, Option<f64>>(4), "bos": s.get::<_, bool>(5)}))
        .collect(),
    ))
}

/// Sorgunun ayrıntı istekleriyle toplanan verisi (araç: mahrumiyet + otopark + açık plaka; tapu: hisse + takyidat).
#[derive(Debug, Clone, Default)]
pub enum Ayrinti {
    #[default]
    Yok,
    Arac(Vec<crate::sorgu_varlik::AracAyrinti>),
    Tapu(Vec<crate::sorgu_varlik::TasinmazAyrinti>),
    /// SGK alt sorguları: (alt sorgu kodu, yanıt).
    Sgk(Vec<(String, Option<Value>)>),
}

/// UYAP'ın banka haczi listesini (`getBankaHacziParams_brd` yanıtının ilk dizisi) yazar ve rehberi yeniden eşler.
pub fn uyap_bankalari_yaz<C: GenericClient>(c: &mut C, params: &Value) -> Result<usize, String> {
    let liste = params.get(0).and_then(Value::as_array).ok_or("UYAP banka listesi beklenen biçimde değil.")?;
    let mut n = 0;
    for b in liste {
        let Some(id) = b["ilgiliKisiIlkKisiKurumId"].as_i64() else { continue };
        let ad = teb::metin(b, "ilgili").trim().to_string();
        if ad.is_empty() {
            continue;
        }
        c.execute(
            "INSERT INTO uyap_banka (id, ad, mersis_no, guncelleme) VALUES ($1, $2, $3, now())
             ON CONFLICT (id) DO UPDATE SET ad = EXCLUDED.ad, mersis_no = EXCLUDED.mersis_no, guncelleme = now()",
            &[&id, &crate::icra_veri::kirp(&ad, 300), &crate::icra_veri::kirp(teb::metin(b, "mersisNo").trim(), 20)],
        )
        .map_err(hata)?;
        n += 1;
    }
    rehberi_esle(c)?;
    Ok(n)
}

/// Onaylanmamış rehber satırlarına otomatik eşleşme önerir. UYAP listesi varken karşılığı bulunamayan banka
/// "listede_yok" olur (listede birden çok aday varsa öneri boş kalır, kullanıcı seçer).
pub fn rehberi_esle<C: GenericClient>(c: &mut C) -> Result<(), String> {
    let liste: Vec<(i64, String)> = c.query("SELECT id, ad FROM uyap_banka", &[]).map_err(hata)?.iter().map(|s| (s.get(0), s.get(1))).collect();
    if liste.is_empty() {
        return Ok(());
    }
    let bekleyen: Vec<(i32, String)> = c
        .query("SELECT eft_kodu, sorgu_adi FROM banka_rehberi WHERE durum <> 'onaylandi' AND uyap_banka_id IS NULL", &[])
        .map_err(hata)?
        .iter()
        .map(|s| (s.get(0), s.get(1)))
        .collect();
    for (eft, ad) in bekleyen {
        let oneri = banka_esle(&ad, &liste);
        let cok_aday = oneri.is_none() && {
            let k = banka_kelimeleri(&ad);
            liste.iter().filter(|(_, a)| banka_kelimeleri(a) == k).count() > 1
        };
        let durum = if oneri.is_some() || cok_aday { "bekliyor" } else { "listede_yok" };
        c.execute(
            "UPDATE banka_rehberi SET uyap_banka_id = $2, durum = $3, guncelleme = now() WHERE eft_kodu = $1",
            &[&eft, &oneri, &durum],
        )
        .map_err(hata)?;
    }
    Ok(())
}

/// UYAP banka listesi yeniden alınmalı mı: rehberde eşleşmesi olmayan banka var ve liste hiç alınmamış ya da eski.
pub fn banka_listesi_gerekli<C: GenericClient>(c: &mut C) -> Result<bool, String> {
    Ok(c.query_one(
        "SELECT EXISTS (SELECT 1 FROM banka_rehberi WHERE uyap_banka_id IS NULL AND durum <> 'onaylandi')
            AND NOT EXISTS (SELECT 1 FROM uyap_banka WHERE guncelleme > now() - make_interval(days => $1))",
        &[&BANKA_LISTESI_GUN],
    )
    .map_err(hata)?
    .get(0))
}

/// Kullanıcının rehber kararı: `uyap_banka` verilirse o bankaya eşlenip onaylanır; None ve `listede_yok` true ise
/// "UYAP listesinde yok" olarak onaylanır.
pub fn rehber_karari<C: GenericClient>(c: &mut C, eft: i32, uyap_banka: Option<i64>, listede_yok: bool) -> Result<(), String> {
    let durum = match (uyap_banka, listede_yok) {
        (Some(_), _) => "onaylandi",
        (None, true) => "listede_yok",
        (None, false) => return Err("Banka seçilmedi.".into()),
    };
    if let Some(id) = uyap_banka {
        if c.query_opt("SELECT 1 FROM uyap_banka WHERE id = $1", &[&id]).map_err(hata)?.is_none() {
            return Err("UYAP banka listesinde böyle bir banka yok.".into());
        }
    }
    let n = c
        .execute(
            "UPDATE banka_rehberi SET uyap_banka_id = $2, durum = $3, guncelleme = now() WHERE eft_kodu = $1",
            &[&eft, &uyap_banka, &durum],
        )
        .map_err(hata)?;
    if n == 0 {
        return Err("Rehberde böyle bir banka yok.".into());
    }
    Ok(())
}

/// Ayarlar → Haciz talepleri: banka rehberi ve UYAP banka listesi.
pub fn rehber_listesi<C: GenericClient>(c: &mut C) -> Result<Value, String> {
    let satirlar: Vec<Value> = c
        .query(
            "SELECT r.eft_kodu, r.sorgu_adi, r.uyap_banka_id, COALESCE(u.ad, ''), r.durum FROM banka_rehberi r
               LEFT JOIN uyap_banka u ON u.id = r.uyap_banka_id ORDER BY (r.durum = 'onaylandi'), r.eft_kodu",
            &[],
        )
        .map_err(hata)?
        .iter()
        .map(|s| json!({"eft": s.get::<_, i32>(0), "sorgu_adi": s.get::<_, String>(1), "uyap_banka_id": s.get::<_, Option<i64>>(2),
                        "uyap_banka_adi": s.get::<_, String>(3), "durum": s.get::<_, String>(4)}))
        .collect();
    let uyap: Vec<Value> = c
        .query("SELECT id, ad FROM uyap_banka ORDER BY ad", &[])
        .map_err(hata)?
        .iter()
        .map(|s| json!({"id": s.get::<_, i64>(0), "ad": s.get::<_, String>(1)}))
        .collect();
    Ok(json!({"rehber": satirlar, "uyap_bankalari": uyap}))
}

/// Borçlunun (dosyadaki) işlem durumu: aktif | pasif | beklemede.
pub fn borclu_islem_durumu_ata<C: GenericClient>(
    c: &mut C,
    bag: i64,
    durum: crate::icra_veri::IslemDurumu,
    notu: &str,
    bekleme_bitis: Option<chrono::NaiveDate>,
) -> Result<(), String> {
    let bitis = if durum == crate::icra_veri::IslemDurumu::Beklemede { bekleme_bitis } else { None };
    let n = c
        .execute(
            "UPDATE dosya_taraf SET islem_durumu = $2, islem_durumu_notu = $3, islem_durumu_tarihi = now(), bekleme_bitis_tarihi = $4
              WHERE id = $1 AND rol = 'borclu'",
            &[&bag, &durum.kod(), &notu.trim(), &bitis],
        )
        .map_err(hata)?;
    if n == 0 {
        return Err("Borçlu bulunamadı.".into());
    }
    Ok(())
}

/// Haciz talebi ayarları (Ayarlar → Haciz talepleri). Sabit kurallar (bütün hesaplar, maaş hariç, doğmuş ve doğacak
/// haklar dahil) ayarda bilgi olarak döner.
pub fn haciz_ayarlari<C: GenericClient>(c: &mut C) -> Result<Value, String> {
    let kayit = c
        .query_opt("SELECT deger FROM buro_ayar WHERE anahtar = $1", &[&HACIZ_AYARI])
        .map_err(hata)?
        .map(|s| s.get::<_, Value>(0))
        .unwrap_or(Value::Null);
    let evrak = kayit["banka_evrak"].as_str().filter(|e| ["IHB", "MZK"].contains(e)).unwrap_or("IHB");
    Ok(json!({
        "banka_evrak": evrak,
        "diger_borclular": kayit["diger_borclular"].as_bool().unwrap_or(false),
        "sabit": ["Bütün hesap türleri seçilir.", "Maaş hesabı hariç tutulur.", "Doğmuş ve doğacak hak ve alacaklar dahildir."],
    }))
}

pub fn haciz_ayarlari_yaz<C: GenericClient>(c: &mut C, g: &Value) -> Result<Value, String> {
    let evrak = teb::metin(g, "banka_evrak");
    if !["IHB", "MZK"].contains(&evrak.as_str()) {
        return Err("Banka haczi evrakı geçersiz (89/1 ihbarnamesi ya da haciz müzekkeresi).".into());
    }
    let diger = g["diger_borclular"].as_bool().ok_or("“Diğer borçlular eklensin mi” seçilmedi.")?;
    c.execute(
        "INSERT INTO buro_ayar (anahtar, deger) VALUES ($1, $2)
         ON CONFLICT (anahtar) DO UPDATE SET deger = EXCLUDED.deger, guncellendi = now()",
        &[&HACIZ_AYARI, &json!({"banka_evrak": evrak, "diger_borclular": diger})],
    )
    .map_err(hata)?;
    haciz_ayarlari(c)
}

/// Dosya paneli: borçlular, işlem durumları ve her türün son sorgusu (bugün mü, kalan hak, bankalar).
pub fn dosya_sorgulari<C: GenericClient>(c: &mut C, dosya: i64) -> Result<Value, String> {
    let ad = crate::icra_api::ad_sql("t");
    let borclular = c
        .query(
            &format!(
                "SELECT x.id, {ad}, x.islem_durumu, x.islem_durumu_notu, to_char(x.bekleme_bitis_tarihi, 'YYYY-MM-DD'),
                        x.uyap_kisi_kurum_id IS NOT NULL, t.tur = 'tuzel'
                   FROM dosya_taraf x JOIN taraf t ON t.id = x.taraf_id
                  WHERE x.dosya_id = $1 AND x.rol = 'borclu' AND x.uyapta_gorulmedi IS NULL ORDER BY x.sira, x.id"
            ),
            &[&dosya],
        )
        .map_err(hata)?;
    let mut out = Vec::new();
    // Programdan bankalara gönderilen haciz talepleri (banka_haczi_gonder; 01.12.2026): banka satırında gösterilir.
    let banka_gonderimleri = crate::banka_haczi_gonder::son_gonderimler(c, dosya)?;
    // Alacak / araç / taşınmaz / SGK haczi gönderimleri (05.12.2026): ilgili sorgunun "program" alanında.
    let varlik_gonderimleri = crate::varlik_haczi_gonder::program_gonderimleri(c, dosya)?;
    for b in &borclular {
        let bag: i64 = b.get(0);
        let mut son = serde_json::Map::new();
        for tur in TURLER {
            let Some(s) = c
                .query_opt(
                    "SELECT id, to_char(sorgulama_zamani, 'DD.MM.YYYY HH24:MI'), durum, hata_metni, kalan_once, kalan_sonra,
                            sorgulama_zamani >= date_trunc('day', now())
                       FROM borclu_sorgu WHERE borclu_id = $1 AND sorgu_turu = $2 ORDER BY sorgulama_zamani DESC LIMIT 1",
                    &[&bag, tur],
                )
                .map_err(hata)?
            else {
                continue;
            };
            let id: i64 = s.get(0);
            let mut kayit = json!({"id": id, "zaman": s.get::<_, String>(1), "durum": s.get::<_, String>(2), "hata": s.get::<_, String>(3),
                                   "kalan_once": s.get::<_, Option<i32>>(4), "kalan_sonra": s.get::<_, Option<i32>>(5), "bugun": s.get::<_, bool>(6)});
            if *tur == "banka" {
                kayit["bankalar"] = Value::Array(
                    c.query(
                        "SELECT b.banka_adi, b.eft_kodu, COALESCE(u.ad, ''), COALESCE(r.durum, ''), u.id FROM sorgu_banka b
                           LEFT JOIN banka_rehberi r ON r.eft_kodu = b.eft_kodu LEFT JOIN uyap_banka u ON u.id = r.uyap_banka_id
                          WHERE b.sorgu_id = $1 ORDER BY b.sira",
                        &[&id],
                    )
                    .map_err(hata)?
                    .iter()
                    .map(|r| {
                        let ad: String = r.get(0);
                        let anahtar = crate::icra_haciz_varlik::banka_anahtari(&ad);
                        // Bu borçlu için bu bankaya programdan son gönderim (gün, sonuç).
                        let program = banka_gonderimleri.iter().find(|g| g.0 == bag && g.1.contains(&anahtar)).map(|g| json!({"gun": g.2, "sonuc": g.3}));
                        json!({"ad": ad, "eft": r.get::<_, Option<i32>>(1), "uyap_adi": r.get::<_, String>(2), "rehber": r.get::<_, String>(3),
                               "uyap_id": r.get::<_, Option<i64>>(4), "anahtar": anahtar, "program": program})
                    })
                    .collect(),
                );
            }
            if *tur == "arac" {
                kayit["araclar"] = crate::sorgu_varlik::arac_sonuclari(c, id)?;
            }
            if *tur == "tapu" {
                kayit["tasinmazlar"] = crate::sorgu_varlik::tapu_sonuclari(c, id)?;
            }
            if *tur == "sgk" {
                kayit["altlar"] = crate::sorgu_sgk::sgk_sonuclari(c, id)?;
            }
            if *tur == "sgk_haciz" {
                kayit["kayitlar"] = crate::sorgu_sgk::sgk_haciz_sonuclari(c, id)?;
            }
            if *tur == "posta_ceki" {
                kayit["hesaplar"] = posta_sonuclari(c, id)?;
            }
            if *tur == "firma" {
                kayit["sirketler"] = firma_sonuclari(c, id)?;
            }
            if *tur == "icra_dosyasi" {
                kayit["dosyalar"] = icra_dosyasi_sonuclari(c, id)?;
                if let Some(l) = kayit["dosyalar"].as_array_mut() {
                    for f in l {
                        let a = crate::alacak_haczi_gonder::dosya_anahtari(f["birim"].as_str().unwrap_or(""), f["dosya_no"].as_str().unwrap_or(""));
                        f["anahtar"] = json!(a);
                    }
                }
            }
            let program_kalemi = match *tur {
                "icra_dosyasi" => Some("alacak"),
                "arac" => Some("arac"),
                "tapu" => Some("tasinmaz"),
                "sgk_haciz" => Some("sgk"),
                _ => None,
            };
            if let Some(pk) = program_kalemi {
                kayit["program"] = Value::Array(
                    varlik_gonderimleri.iter().filter(|g| g.0 == pk && g.1 == bag).map(|g| json!({"anahtarlar": g.2, "gun": g.3, "sonuc": g.4})).collect(),
                );
            }
            if *tur == "mernis" {
                kayit["adres"] = c
                    .query_opt("SELECT adres FROM sorgu_mernis WHERE sorgu_id = $1 ORDER BY id LIMIT 1", &[&id])
                    .map_err(hata)?
                    .map(|r| json!(r.get::<_, String>(0)))
                    .unwrap_or(Value::Null);
            }
            son.insert(tur.to_string(), kayit);
        }
        let isverenler = crate::sorgu_sgk::borclu_isverenleri(c, bag)?;
        let sirketler = borclu_sirketleri(c, bag)?;
        let alacakli_dosyalar = borclu_alacakli_dosyalari(c, bag)?;
        out.push(json!({"bag": bag, "ad": b.get::<_, String>(1), "islem_durumu": b.get::<_, String>(2), "islem_notu": b.get::<_, String>(3),
                        "bekleme_bitis": b.get::<_, Option<String>>(4), "uyap_kimligi": b.get::<_, bool>(5), "son": son,
                        "isverenler": isverenler, "sirketler": sirketler, "alacakli_dosyalar": alacakli_dosyalar,
                        "kurum": b.get::<_, bool>(6)}));
    }
    let islem: Option<String> = c.query_opt("SELECT islem_durumu FROM dosya WHERE id = $1", &[&dosya]).map_err(hata)?.map(|s| s.get(0));
    let sgk_altlari: Vec<Value> = crate::sorgu_sgk::ALT_SORGULAR.iter().map(|a| json!({"kod": a.0, "ad": a.2})).collect();
    Ok(json!({"dosya_islem_durumu": islem, "borclular": out, "turler": TURLER, "sgk_altlari": sgk_altlari}))
}

// ── UYAP (tek dosya işinin sorgu adımı) ─────────────────────────────────────────────────────────

/// Bir dosyanın borçlu sorguları (tek dosya işi `icra_guncelle::tek_dosya` ve toplu sıra `icra_sorgu_sira::calistir`):
/// kesinleşme → hak → her kalem için sorgu → hak → kayıt. Hak biterse durur; ücretli onaya girmez.
///
/// Sıra: tek dosya işinde borçlu borçlu (her borçluda istenen türler); toplu sırada `istek.kalemler` sırasıyla.
pub(crate) async fn sorgu_adimi<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, etiket: &str, istek: &SorguIstegi) -> Result<AdimSonucu, String> {
    let mut sonuc = AdimSonucu::default();
    let toplu = !istek.kalemler.is_empty();
    let isler: Vec<(i64, String)> = if toplu {
        istek.kalemler.clone()
    } else {
        istek.borclular.iter().flat_map(|b| istek.turler.iter().map(move |tur| (*b, tur.clone()))).collect()
    };
    let mut istenen: Vec<i64> = Vec::new();
    for (b, _) in &isler {
        if !istenen.contains(b) {
            istenen.push(*b);
        }
    }
    let (dosya_islem, adaylar) = vt(move |c| adaylar(c, dosya, &istenen)).await?;
    let dosya_no: String = vt(move |c| {
        Ok(c.query_one("SELECT dosya_no FROM dosya WHERE id = $1", &[&dosya]).map_err(hata)?.get::<_, String>(0))
    })
    .await?;
    // Toplu sırada sorgu başına satır yazılmaz (binlerce satır olurdu); sonuçlar sıranın özetinde toplanır.
    let rapor = |m: String| {
        if !toplu {
            t.inner.lock().unwrap().rapor.push(m)
        }
    };
    if dosya_islem != "aktif" {
        rapor(format!("Borçlu sorgusu yapılmadı: dosya “{dosya_islem}” durumunda (yalnız aktif dosyalar sorgulanır)."));
        return Ok(sonuc);
    }
    let mut adaylar: Vec<Aday> = adaylar
        .into_iter()
        .filter(|a| {
            let aktif = a.islem == "aktif";
            if !aktif {
                rapor(format!("{}: “{}” durumunda, sorgulanmadı.", a.borclu.ad, a.islem));
            }
            aktif
        })
        .collect();
    if adaylar.is_empty() {
        rapor("Borçlu sorgusu: sorgulanacak aktif borçlu yok.".into());
        return Ok(sonuc);
    }
    // Takibi itirazlı / durdurulmuş borçlu (kullanıcı kararı 29.11.2026) sorgulanmaz; hepsi öyleyse UYAP'a hiç gidilmez.
    adaylar.retain(|a| {
        let durmus = crate::icra_sorgu_liste::durmus_mu(&a.kesinlesme);
        if durmus {
            rapor(format!("{}: takibi itirazlı ya da durdurulmuş, sorgulanmadı (hak harcanmadı).", a.borclu.ad));
            sonuc.atlanan.push((a.borclu.bag, String::new(), DURMUS_NEDENI.into()));
        }
        !durmus
    });
    if adaylar.is_empty() {
        rapor("Borçlu sorgusu: takibi süren borçlu yok (itirazlı / durdurulmuş); UYAP'a istek atılmadı.".into());
        return Ok(sonuc);
    }
    // Toplu sırada ilerleme bütün sıranındır (`icra_sorgu_sira::calistir` kurar); tek dosyada bu adımın.
    if !toplu {
        t.asama("sorgu", isler.iter().filter(|(b, _)| adaylar.iter().any(|a| a.borclu.bag == *b)).count());
    }
    // Kesinleşen borçlu listesi (1 istek) yalnız gerekince okunur (tasarruf, 29.11.2026). Seçilen borçluların hepsinin
    // kesinleşmesi UYAP'tan yakın zamanda okunmuş ve UYAP kimliği kayıtlıysa liste atlanır, kayıtlı kimlikle sorulur.
    // Biri bile eksikse liste okunur ve hepsini birden tazeler. Kayıt eskimişse (kesinleşme kalkmış ya da kimlik
    // değişmiş) UYAP sorguyu reddeder; o zaman liste aşağıda, döngünün içinde okunur.
    let kayitli: HashMap<i64, i64> = adaylar.iter().filter_map(|a| a.kayitli_kimlik.map(|k| (a.borclu.bag, k))).collect();
    let mut liste_okundu = kayitli.len() < adaylar.len();
    let mut kimlikler = if liste_okundu {
        t.mesaj_yaz(format!("{etiket}: takibi kesinleşen borçlular UYAP'tan okunuyor…"));
        match kesinlesenleri_oku(t, u, dosya, uyap_id, &adaylar).await? {
            Ok(k) => k,
            Err(n) => {
                t.uyari(format!("{etiket}: takibi kesinleşen borçlular okunamadı ({n}); sorgu yapılmadı"));
                sonuc.okunamadi = Some(n);
                return Ok(sonuc);
            }
        }
    } else {
        rapor("Kesinleşme ve UYAP kimliği kayıtlı: kesinleşen borçlu listesi yeniden okunmadı (1 istek az).".into());
        kayitli
    };
    // Kesinleşen borçlu listesinde çıkmayan borçlu (07.12.2026, kullanıcı: "Uyapta kesinleştirilmiş ise kesinleşmiştir"):
    // liste bazı kesinleşmiş borçluları göstermiyor. Böyle borçlu UYAP'ın borçlu bazındaki denetimiyle sorulur (borçlu
    // listesi 1 istek + borçlu başına 1 istek; hak düşmez). Kesinleşmişse sorgu yapılır. Kesinleşmemişse yalnız
    // kesinleşme gerektirmeyen sorgular (MERNİS) yapılır; öteki kalemleri aşağıda "kesinleşmiş görünmüyor" diye atlanır.
    let eksik: Vec<Aday> = adaylar.iter().filter(|a| !kimlikler.contains_key(&a.borclu.bag)).cloned().collect();
    let mut serbest: HashMap<i64, i64> = HashMap::new();
    if !eksik.is_empty() {
        t.mesaj_yaz(format!("{etiket}: kesinleşen listede görünmeyen borçlunun kesinleşmesi UYAP'ta denetleniyor…"));
        match crate::icra_kesinlestirme::borclu_listesi(t, u, dosya, uyap_id).await? {
            Ok(bl) => {
                for a in &eksik {
                    match crate::icra_kesinlestirme::kesinlesme_denetle(t, u, dosya, uyap_id, &bl, &a.borclu).await? {
                        crate::icra_kesinlestirme::Denetim::Kesin(k) => {
                            rapor(format!("{}: kesinleşen borçlu listesinde yok ama UYAP'ın kesinleşme denetimi kesinleşmiş diyor; sorgulanıyor.", a.borclu.ad));
                            kimlikler.insert(a.borclu.bag, k);
                        }
                        crate::icra_kesinlestirme::Denetim::Degil(k) => {
                            serbest.insert(a.borclu.bag, k);
                        }
                        crate::icra_kesinlestirme::Denetim::Bilinmiyor(n) => rapor(format!("{}: {n}.", a.borclu.ad)),
                    }
                }
            }
            Err(n) => rapor(format!("{n}; kesinleşme borçlu bazında denetlenemedi.")),
        }
    }
    adaylar.retain(|a| {
        let var = kimlikler.contains_key(&a.borclu.bag);
        if !var {
            let gerekenler: Vec<&str> = isler.iter().filter(|(b, tur)| *b == a.borclu.bag && kesinlesme_gerekir(tur)).map(|(_, tur)| tur.as_str()).collect();
            if !gerekenler.is_empty() {
                rapor(format!("{}: UYAP'ta takibi kesinleşmiş görünmüyor, {} sorgulanmadı (hak harcanmadı).", a.borclu.ad, gerekenler.join(", ")));
            }
            if serbest.contains_key(&a.borclu.bag) {
                for tur in gerekenler {
                    sonuc.atlanan.push((a.borclu.bag, tur.to_string(), "UYAP'ta takibi kesinleşmiş görünmüyor".into()));
                }
                return true;
            }
            sonuc.atlanan.push((a.borclu.bag, String::new(), "UYAP'ta takibi kesinleşmiş görünmüyor".into()));
        }
        var
    });
    let mut banka_sorgulandi = false;
    // Dosyanın bilinen kalan hakkı (None: henüz okunmadı ya da son okuma başarısız → sıradaki kalemde yeniden okunur).
    let mut hak: Option<i64> = None;
    {
        // Dizinle dönülür: kimliği değişmiş çıkan borçlunun sorgusu aynı kalemde bir kez yeniden denenir.
        let mut sira = 0;
        while sira < isler.len() {
            let (bag, tur) = &isler[sira];
            sira += 1;
            // Aktif olmayan ya da takibi kesinleşmemiş borçlunun kalemleri yukarıda raporlandı.
            let Some(a) = adaylar.iter().find(|a| a.borclu.bag == *bag).cloned() else { continue };
            let kisi = match kimlikler.get(&a.borclu.bag) {
                Some(k) => Some(*k),
                None if !kesinlesme_gerekir(tur) => serbest.get(&a.borclu.bag).copied(),
                None => None,
            };
            let Some(kisi) = kisi else {
                if !toplu {
                    t.ilerle();
                }
                continue;
            };
            t.ind.iptal_kontrol()?;
            let (bag, tur_s) = (a.borclu.bag, tur.clone());
            if tur == "icra_dosyasi" {
                // UYAP bu sorguyu yalnız alacaklı vekiline yaptırır ("Dosyada ALACAKLI vekili değilsiniz"; hak düşmez).
                if vt(move |c| alacakli_vekili_mi(c, dosya)).await? == Some(false) {
                    rapor(format!("{}: İcra Dosyası sorgusu yapılmadı — bu dosyada alacaklı vekili değiliz.", a.borclu.ad));
                    sonuc.atlanan.push((bag, tur.clone(), "bu dosyada alacaklı vekili görünmüyoruz".into()));
                    t.ilerle();
                    continue;
                }
                if a.kurum && istek.il.is_none() {
                    rapor(format!("{}: kurum borçluda İcra Dosyası sorgusu için il seçilmeli (UYAP il ister).", a.borclu.ad));
                    sonuc.atlanan.push((bag, tur.clone(), "kurum borçluda il seçilmeli (dosya kartından sorgulanır)".into()));
                    t.ilerle();
                    continue;
                }
            }
            // Kurum (şirket) borçluda SGK'nın kişi alt sorguları (4/A, 4/B, 4/C çalışan ve emekli) anlamsız: yalnız iş yeri
            // sorgusu yapılır; seçilmemişse SGK kalemi atlanır (kullanıcı 13.12.2026: "gereksiz zaman alıyor, gereksiz
            // istek atıyor").
            let sgk_alt: Vec<String> = sgk_alt_borcluya(&istek.sgk_alt, a.kurum);
            if tur == "sgk" && sgk_alt.is_empty() {
                rapor(format!("{}: kurum borçluda SGK kişi sorguları yapılmaz; iş yeri sorgusu seçilmedi.", a.borclu.ad));
                sonuc.atlanan.push((bag, tur.clone(), "kurum borçluda SGK kişi sorguları yapılmaz".into()));
                t.ilerle();
                continue;
            }
            // Tek dosya işinde SGK hep yeniden sorulur (alt sorguları kullanıcı seçer); toplu sırada o da atlanır.
            if (toplu || tur != "sgk") && !istek.tekrar && vt(move |c| bugun_sorgulandi(c, bag, &tur_s)).await? {
                rapor(format!("{}: {tur} bugün zaten sorgulandı; yeniden sorulmadı (hak korunur).", a.borclu.ad));
                t.ilerle();
                continue;
            }
            // Hak zinciri: dosyada bir kez başta okunur; sonra her sorgunun ardından okunan değer kullanılır.
            if hak.is_none() {
                t.mesaj_yaz(format!("{}: {tur} sorgusu — kalan hak okunuyor…", a.borclu.ad));
                hak = kalan_hak(&dosya_istegi_at(t, u, BAKIYE, dosya, uyap_id, json!({})).await?);
                sonuc.hak = hak.or(sonuc.hak);
            }
            let once = hak;
            match once {
                None => {
                    t.uyari(format!("{etiket}: kalan sorgu hakkı okunamadı; ücretli sorguya girmemek için sorgu yapılmadı"));
                    sonuc.okunamadi = Some("kalan sorgu hakkı okunamadı".into());
                    break;
                }
                Some(n) if n < 1 => {
                    rapor(format!("Ücretsiz sorgu hakkı bitti (kalan {n}); kalan sorgular yapılmadı. Hak gece yarısından sonra yenilenir."));
                    break;
                }
                _ => {}
            }
            // Her yol sorgunun UYAP'ta başarısız olup olmadığını (hata / ret) bildirir.
            let basarisiz = 'kalem: {
                if tur == "sgk" {
                    // SGK alt sorguları hak düşürmez (canlı 28.11.2026); hak grubun sonunda bir kez okunur.
                    let (h, b) = sgk_adimi(t, u, dosya, uyap_id, kisi, &a.borclu, &sgk_alt, once, toplu).await?;
                    hak = h;
                    sonuc.hak = hak.or(sonuc.hak);
                    break 'kalem b;
                }
                if tur == "icra_dosyasi" {
                    let (h, b) = icra_dosyasi_adimi(t, u, dosya, uyap_id, kisi, &a.borclu, once, if a.kurum { istek.il } else { None }, toplu).await?;
                    hak = h;
                    sonuc.hak = hak.or(sonuc.hak);
                    break 'kalem b;
                }
                t.mesaj_yaz(format!("{}: {tur} sorgulanıyor…", a.borclu.ad));
                let (uc, govde) = match tur.as_str() {
                    "banka" => (BANKA, json!({"kisiKurumId": kisi})),
                    "sgk_haciz" => (crate::sorgu_sgk::SGK_HACIZ, json!({"kisiKurumId": kisi})),
                    "posta_ceki" => (POSTA_CEKI, json!({"kisiKurumId": kisi})),
                    "firma" => (FIRMA, json!({"kisiKurumId": kisi})),
                    "mernis" => (crate::icra_mernis::MERNIS_SORGUSU, json!({"kisiKurumId": kisi})),
                    "arac" => (EGM, json!({"kisiKurumId": kisi, "pageIndex": 0})),
                    "tapu" => (TAKBIS, json!({"kisiKurumId": kisi})),
                    _ => unreachable!("tür istek_coz'da denetlendi"),
                };
                let yanit = dosya_istegi_at(t, u, uc, dosya, uyap_id, govde).await?;
                let (durum, hata_metni) = sonuc_coz(tur, &yanit);
                // Ayrıntılar (hak düşürmez; canlı 28.11.2026): araçta mahrumiyet + otopark + açık plaka, tapuda hisse + takyidat.
                let ayrinti = match (tur.as_str(), durum, &yanit) {
                    ("arac", "var", Some(v)) => {
                        let a = arac_ayrintilari(t, u, dosya, uyap_id, kisi, &dosya_no, &a.borclu.ad, v).await?;
                        Ayrinti::Arac(a)
                    }
                    ("tapu", "var", Some(v)) => Ayrinti::Tapu(tapu_ayrintilari(t, u, dosya, uyap_id, kisi, &a.borclu.ad, v).await?),
                    _ => Ayrinti::Yok,
                };
                // Kalan hak sorgudan (ve ayrıntılarından) sonra bir kez okunur; sıradaki sorgunun "önce" değeri de budur.
                let sonra = kalan_hak(&dosya_istegi_at(t, u, BAKIYE, dosya, uyap_id, json!({})).await?);
                if let (Some(o), Some(s)) = (once, sonra) {
                    if o - s > 1 {
                        t.uyari(format!("{}: {tur} sorgusu sorgu hakkını {o}→{s} düşürdü (birden fazla; beklenmiyordu)", a.borclu.ad));
                    }
                }
                hak = sonra;
                sonuc.hak = hak.or(sonuc.hak);
                let ozet = match (tur.as_str(), durum, &ayrinti) {
                    ("banka", "var", _) => format!("{} banka", yanit.as_ref().map(|v| banka_satirlari(v).len()).unwrap_or(0)),
                    ("arac", "var", Ayrinti::Arac(a)) => format!("{} araç", a.len()),
                    ("mernis", "var", _) => yanit.as_ref().and_then(crate::icra_mernis::mernis_adresi).map(|a| a.ham).unwrap_or_default(),
                    ("firma", "var", _) => {
                        let (n, ortak) = firma_ozeti(&yanit.as_ref().map(firma_satirlari).unwrap_or_default());
                        format!("{n} şirket; ortak olduğu: {ortak}")
                    }
                    ("posta_ceki", "var", _) => {
                        let s = yanit.as_ref().map(posta_satirlari).unwrap_or_default();
                        if s.iter().all(posta_bos_mu) {
                            "kayıt var, hesap bilgisi boş".to_string()
                        } else {
                            format!("{} posta çeki hesabı", s.iter().filter(|r| !posta_bos_mu(r)).count())
                        }
                    }
                    ("sgk_haciz", "var", _) => format!(
                        "{} kayıt türü, {} tanesinde talep eklenebilir",
                        yanit.as_ref().map(|v| crate::sorgu_sgk::haciz_satirlari(v).len()).unwrap_or(0),
                        yanit.as_ref().map(|v| crate::sorgu_sgk::haciz_satirlari(v).iter().filter(|x| x.1).count()).unwrap_or(0)
                    ),
                    ("tapu", "var", Ayrinti::Tapu(t)) => format!("{} taşınmaz, {} hisse", t.len(), t.iter().map(|x| x.hisseler.len()).sum::<usize>()),
                    (_, "var", _) => "sonuç var".into(),
                    (_, "yok", _) => "kayıt yok".into(),
                    (_, d, _) => format!("{d}: {hata_metni}"),
                };
                let (tur_s, hm) = (tur.clone(), hata_metni.clone());
                vt(move |c| sorgu_kaydet(c, dosya, bag, &tur_s, durum, &hm, (once, sonra), &yanit, &ayrinti)).await?;
                if durum == "var" {
                    // Varlığın UYAP kimlikleri (şifreli plaka …) bu oturumda geçerli: haciz talebi sorguyu yenilemeden kullanır.
                    crate::varlik_haczi_gonder::sorgu_yapildi(dosya, bag, &tur);
                }
                banka_sorgulandi |= tur == "banka" && durum == "var";
                let hak = match (once, sonra) {
                    (Some(o), Some(s)) => format!(" (kalan hak {o}→{s})"),
                    (Some(o), None) => format!(" (kalan hak {o}→?)"),
                    _ => String::new(),
                };
                rapor(format!("{} {}: {tur} — {ozet}{hak}", if durum == "var" || durum == "yok" { "✔" } else { "⚠️" }, a.borclu.ad));
                t.inner.lock().unwrap().sorgu_yapilan += 1;
                durum == "hata" || durum == "reddedildi"
            };
            // Kayıtlı kimlikle (liste okunmadan) yapılan sorgu başarısız: kayıt eskimiş olabilir. Liste şimdi okunur
            // (adım başına en çok bir kez): kesinleşmesi kalkan borçlunun kalan kalemleri atlanır; kimliği değişen
            // borçlunun bu sorgusu yeni kimlikle bir kez yeniden denenir. Hak zinciri bozulmaz: her yol sorgudan sonra
            // kalan hakkı okumuştur.
            // UYAP "kesinleşmemiş" diye reddettiyse borçlu bazındaki denetimin işareti kalkar (şema 0046).
            if basarisiz {
                let _ = vt(move |c| {
                    c.execute(
                        "UPDATE dosya_taraf SET uyap_kesinlesme_denetim = NULL WHERE id = $1 AND uyap_kesinlesme_denetim IS TRUE
                            AND EXISTS (SELECT 1 FROM borclu_sorgu s WHERE s.borclu_id = $1 AND s.durum = 'reddedildi' AND s.sorgulama_zamani > now() - interval '1 minute')",
                        &[&bag],
                    )
                    .map_err(hata)
                })
                .await;
            }
            if basarisiz && !liste_okundu {
                liste_okundu = true;
                t.mesaj_yaz(format!("{etiket}: sorgu yapılamadı; takibi kesinleşen borçlular UYAP'tan okunuyor…"));
                match kesinlesenleri_oku(t, u, dosya, uyap_id, &adaylar).await? {
                    Err(n) => t.uyari(format!("{etiket}: takibi kesinleşen borçlular okunamadı ({n})")),
                    Ok(yeni) => {
                        adaylar.retain(|x| {
                            let var = yeni.contains_key(&x.borclu.bag);
                            if !var {
                                rapor(format!("{}: UYAP'ta takibi artık kesinleşmiş görünmüyor; kalan sorguları yapılmadı.", x.borclu.ad));
                                sonuc.atlanan.push((x.borclu.bag, String::new(), "UYAP'ta takibi kesinleşmiş görünmüyor".into()));
                            }
                            var
                        });
                        let degisti = yeni.get(&a.borclu.bag).is_some_and(|k| *k != kisi);
                        kimlikler = yeni;
                        if degisti {
                            rapor(format!("{}: UYAP kimliği değişmiş; {tur} sorgusu yeni kimlikle yeniden deneniyor.", a.borclu.ad));
                            sira -= 1;
                            continue;
                        }
                    }
                }
            }
            t.ilerle();
        }
    }
    sonuc.liste_okunmadi = !liste_okundu;
    // Banka adlarını UYAP haciz listesine eşlemek için liste gerekiyorsa (hak düşmez).
    if banka_sorgulandi && vt(|c| banka_listesi_gerekli(c)).await? {
        t.mesaj_yaz("UYAP banka haczi listesi alınıyor…");
        match u.post(BANKA_PARAMS, json!({})).await? {
            Some(v) if v.is_array() => {
                let n = vt(move |c| uyap_bankalari_yaz(c, &v)).await?;
                // Toplu sırada da yazılır (otuz günde bir kez olur; kullanıcının onayı gerekir).
                t.inner.lock().unwrap().rapor.push(format!(
                    "UYAP banka haczi listesi alındı ({n} banka); eşleşmeler Ayarlar → Haciz talepleri'nde onayınızı bekliyor."
                ));
            }
            v => t.uyari(format!("UYAP banka haczi listesi alınamadı ({})", crate::icra_kesinlestirme::neden(&v))),
        }
    }
    Ok(sonuc)
}

/// Gerçek veritabanı + sahte UYAP üzerinde senaryo; `veritabani::tests::uctan_uca` içinden çağrılır.
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    use std::sync::atomic::{AtomicI64, Ordering};
    use std::sync::Arc;

    use crate::icra_guncelle::{Kapsam, Mod, SahteUyap};
    use crate::icra_kayit as kayit;
    use crate::icra_veri::{dosya_kunyesi_kaydet, IslemDurumu, YargiTuru};
    let sessiz = |_: &str| {};
    let rec = json!({"dosyaId": "x", "dosyaNo": "2026/301", "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35,
                     "dosyaTur": "İcra Dosyası", "birimAdi": "Sorgu 1. İcra Dairesi", "birimId": 98001, "dosyaAcilisTarihi": "01.06.2026"});
    let (d, _) = dosya_kunyesi_kaydet(c, &rec, Some(YargiTuru::Icra.kod())).unwrap();
    kayit::dosya_taraf_kaydet(c, d, &[json!({"adi": "SORGU BANKASI A.Ş.", "rol": "Alacaklı", "kisiKurum": "Kurum"}),
                                      json!({"adi": "AYŞE SORGU", "rol": "Borçlu", "kisiKurum": "Kişi"}),
                                      json!({"adi": "MEHMET SORGU", "rol": "Borçlu", "kisiKurum": "Kişi"}),
                                      json!({"adi": "PASİF SORGU", "rol": "Borçlu", "kisiKurum": "Kişi"})], &sessiz)
        .unwrap();
    // Borçlu listesi tam sayılır: üç borçlu birlikte verilir (eksik olan "UYAP'ta görünmüyor" işaretlenirdi).
    kayit::borclu_kimliklerini_kaydet(c, d, &[json!({"kisiTumDVO": {"adi": "AYŞE", "soyadi": "SORGU", "tcKimlikNo": "22222222220"}}),
                                              json!({"kisiTumDVO": {"adi": "MEHMET", "soyadi": "SORGU"}}),
                                              json!({"kisiTumDVO": {"adi": "PASİF", "soyadi": "SORGU"}})], &sessiz)
        .unwrap();
    let bag = |c: &mut postgres::Client, ad: &str| -> i64 {
        c.query_one(
            "SELECT x.id FROM dosya_taraf x JOIN taraf t ON t.id = x.taraf_id WHERE x.dosya_id = $1 AND x.rol = 'borclu' AND t.ad = $2",
            &[&d, &ad],
        )
        .unwrap()
        .get(0)
    };
    let (ayse, mehmet, pasif) = (bag(c, "AYŞE"), bag(c, "MEHMET"), bag(c, "PASİF"));
    borclu_islem_durumu_ata(c, pasif, IslemDurumu::Pasif, "vefat", None).unwrap();

    // Sahte UYAP: Ayşe takibi kesinleşmiş (kisiKurumId 111), Mehmet değil; hak her banka sorgusunda 1 düşer.
    let hak = Arc::new(AtomicI64::new(5));
    let h2 = hak.clone();
    // Borçlu bazındaki kesinleşme denetiminin yanıtı (Mehmet listede yok; denetim önce "değil", sonra "kesinleşmiş").
    let denetim_kesin = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let dk2 = denetim_kesin.clone();
    let yeni_uyap = move || {
        let h = h2.clone();
        let dk = dk2.clone();
        SahteUyap::yeni(Box::new(move |uc: &str, _g: &Value| {
            let _g = _g.clone();
            if uc == crate::icra_kesinlestirme::KESINLESME_DENETIMI {
                return Ok(Some(json!({"islemSonucu": "", "basarilimi": _g["kisiKurumId"] == 222 && dk.load(Ordering::SeqCst)})));
            }
            Ok(Some(match uc {
                u if u == crate::icra_kesinlestirme::KESINLESEN_LISTESI => json!([{"guncelKisiKurumId": 111, "tarafAdi": "AYŞE SORGU",
                    "kisiKurumBilgileriDVO": {"kisiTumDVO": {"adi": "AYŞE", "soyadi": "SORGU", "tcKimlikNo": "22222222220"}}}]),
                BAKIYE => json!({"sorguKalanIslemSayisi": h.load(Ordering::SeqCst), "ucretsizSorguLimit": 5}),
                BANKA => {
                    h.fetch_sub(1, Ordering::SeqCst);
                    json!({"sorguTarihi": "28/11/2026 09:56", "sorguSonucu": true, "hasData": true, "sorguSonucDVO": [
                        {"bankaAdi": "T.C. ZİRAAT BANKASI A.Ş.", "eftKodu": 10, "logo": [1, 2, 3]},
                        {"bankaAdi": "T.O.M. KATILIM BANKASI A.Ş.", "eftKodu": 213, "logo": [4]}]})
                }
                BANKA_PARAMS => json!([[{"ilgili": "TÜRKİYE CUMHURİYETİ ZİRAAT BANKASI ANONİM ŞİRKETİ", "ilgiliKisiIlkKisiKurumId": 183262875},
                                        {"ilgili": "ZİRAAT KATILIM BANKASI ANONİM ŞİRKETİ", "ilgiliKisiIlkKisiKurumId": 165057828}], [], [], []]),
                EGM => {
                    h.fetch_sub(1, Ordering::SeqCst);
                    json!({"sorguSonucDVO": {"aracBilgileri": {"aracSayisi": 1, "aracList": [
                        {"plaka": "35****31", "marka": "RENAULT", "model": "2016", "ticariAd": "CLIO", "renk": "BEYAZ", "cins": "OTOMOBİL",
                         "plakaSifreli": "SIFRE1"}]}}, "sorguSonucu": false, "hasData": false})
                }
                MAHRUMIYET => json!({"sorguSonucDVO": {"otoparkSorguHatali": false,
                    "otoparkBilgileri": [{"parkaCekilmeTarihi": "4.10.2019 12:27:00", "parkaCekilmeNedeni": "KTK 61", "otoparkAdi": "ALSANCAK OTOPARKI",
                                          "otoparkIl": "İZMİR", "otoparkIlce": "KONAK", "teslimDurumu": "Sahibine teslim"}],
                    "mahrumiyetBilgileri": {"hataMesaj": "EGM ile baglanti kurulamadi.", "hatakod": -1, "output": [
                        {"turu": "8", "takyidatAdi": "REHİNLİ (R)", "kurumAd": "NurolBank", "ekleyenBirim": "NurolBank- Maslak", "evrakSayisi": "1",
                         "eklemeTarihSaat": "10.01.2024 16:18:59"},
                        {"turu": "3", "takyidatAdi": "HACİZLİ(H)", "kurumAd": "Adalet Bakanlığı", "ekleyenBirim": "Ankara 5. İcra Dairesi",
                         "evrakSayisi": "2023-13209 İcra", "eklemeTarihSaat": "30.06.2011 15:46:58"},
                        {"turu": "3", "takyidatAdi": "HACİZLİ(H)", "kurumAd": "Adalet Bakanlığı", "ekleyenBirim": "Sorgu 1. İcra Dairesi",
                         "evrakSayisi": "2026-301 İcra", "eklemeTarihSaat": "21.10.2026 10:27:03"}]}}}),
                TALEP_LISTESI => json!([{"talepKodu": 7, "talepAdi": "Alacaklı Olduğu Dosya"},
                                        {"talepKodu": 0, "talepAdi": "Araç Haczi Talebi", "talepMasrafi": 0}]),
                u if u == crate::icra_kesinlestirme::TALEP_HAZIRLA => json!("<?xml version=\"1.0\"?><template><data><talepAciklama>1-35KE8431 plakalı araca HACİZ konulmasını talep ederim.</talepAciklama></data></template>"),
                u if u.contains("sgk_sskCalisani") => json!({"sorguSonucDVO": {"ilkIseGirisTarihi": "07.02.2006", "sicilNo": "0601200602642",
                    "isyeriBilgileri": [{"isyeriSicilNo": "2-2212-01-01-1304839-035-18-36-003", "isyeriUnvan": "ERER MÜT.DANŞ.GIDA LTD.ŞTİ.   ",
                        "isyeriAdresi": "TORBALI İZMİR", "araciTuru": "Alt İşveren", "sonIseGirisTarihi": "22.07.2026", "vergiNo": "3540306642",
                        "donem": "2026/10", "asilIsverenUnvan": "İŞBİR SÜNGER SANAYİ ANONİM ŞİRKETİ.", "asilIsverenVergiNo": "4810071142",
                        "asilIsverenSicilNo": "2-2212-01-01-1304839-035-18-36-000", "asilIsverenAdres": "TORBALI"}]}, "sorguSonucu": true}),
                u if u.contains("sgk_bagkurCalisani") => json!({"sorguSonucDVO": {"tescilKaydi4B": [{"bagNo": "1303267322", "tescilTarihi": "19.04.2008",
                    "terkTarihi": "03.04.2026", "terkAciklama": "#01-İşi Bırakma", "meslekIli": "İZMİR", "meslekIlcesi": "ÇEŞME"}]}, "sorguSonucu": true}),
                u if u.contains("sgk_isYeri") => json!({"sorguSonucDVO": {"borcluKisiMi": true, "yoneticiler": [],
                    "yoneticiHataMesaji": "Borçluya ait SGK İşyeri Yetkili kaydı bulunmamaktadır.", "isyerleri": [
                        {"siraNo": "1331443", "unvan": "AYŞE SORGU", "il": "35", "mahiyet": "MARKET İŞLT.", "adres": "NARLIDERE",
                         "yoneticiler": [{"tcKimlikNo": "22222222220", "adi": "AYŞE", "soyadi": "SORGU", "yoneticiKod": "İŞVEREN", "dogumTarihi": "25.04.1983"}]},
                        {"siraNo": "1417308", "unvan": "AYŞE SORGU", "il": "35", "mahiyet": "İNŞAAT", "adres": "KARABAĞLAR", "yoneticiler": []}]},
                    "sorguSonucu": true}),
                u if u.contains("sgk_kamuEmekli") => json!({"sorguSonucDVO": {"emekliKaydi4C": {"sicilNo": "55", "bankaAdi": "ZİRAAT", "pay": "1", "payda": "1",
                    "aylikBaslamaTarihi": "01.01.2020"}}, "sorguSonucu": true}),
                u if u.contains("sgk_") && u != crate::sorgu_sgk::SGK_HACIZ => json!({"sorguSonucDVO": {"level": 1, "errorCode": "PRTL_GNL_1-1",
                    "params": ["Borçlunun ilgili kapsamda aktif bir kaydı bulunmamaktadır."]}, "sorguSonucu": false}),
                u if u == crate::sorgu_sgk::SGK_HACIZ => {
                    h.fetch_sub(1, Ordering::SeqCst);
                    json!({"sorguSonucDVO": [{"kisiTipString": "SSK İşvereni (Gerçek)", "show": false}, {"kisiTipString": "Bağ-Kur Sigortalı Aktif", "show": true},
                                             {"kisiTipString": "SSK İşvereni (Araci)", "show": true}], "sorguSonucu": true, "hasData": true})
                }
                POSTA_CEKI => {
                    h.fetch_sub(1, Ordering::SeqCst);
                    json!({"sorguTarihi": "28/11/2026 18:00", "sorguSonucu": true, "hasData": false, "sorguSonucDVO": [
                        {"kimlikNo": 22222222220u64, "vergiNo": 0, "unvan": "", "ad": "AYŞE", "soyad": "SORGU", "babaAd": "X", "anaAd": "", "dogumTarih": 19830425,
                         "hesapSubeAd": "", "hesapBakiye": 0.0, "hacizKoyan": "", "hacizTarih": 0, "hacizTutar": 0.0},
                        {"kimlikNo": 22222222220u64, "ad": "AYŞE", "soyad": "SORGU", "hesapSubeAd": "KONAK", "hesapBakiye": 1250.5,
                         "hacizKoyan": "İzmir 9. İcra Dairesi", "hacizTarih": 20260301, "hacizTutar": 900.0}]})
                }
                // Dosyanın borçlu listesi (kesinleşme gerektirmeyen MERNİS için; Mehmet kesinleşmemiş, kimliği 222).
                crate::icra_guncelle::BORCLU_LISTESI => json!([{"kisiKurumId": 111, "kisiTumDVO": {"adi": "AYŞE", "soyadi": "SORGU", "tcKimlikNo": "22222222220"}},
                                                             {"kisiKurumId": 222, "kisiTumDVO": {"adi": "MEHMET", "soyadi": "SORGU"}}]),
                u if u == crate::icra_mernis::MERNIS_SORGUSU => json!({"sorguSonucu": true, "sorguSonucDVO": {"mernisAdres": {"adresler": [
                    {"mahalle": "Ataşehir", "csbm": "8213 Sk.", "disKapiNo": "19", "icKapiNo": "3", "ilce": "Çiğli", "il": "İzmir", "beyanTarihi": "01.02.2024"}]}}}),
                ICRA_DOSYASI => {
                    let sayfa = _g["pageNumber"].as_i64().unwrap_or(1);
                    if sayfa == 1 {
                        h.fetch_sub(1, Ordering::SeqCst);
                    }
                    let n = if sayfa == 1 { 100 } else { 2 };
                    let satir = |i: i64| json!({"birimAdi": if i % 2 == 0 { "Antalya Genel İcra Dairesi" } else { "Bakırköy 7. İcra Dairesi" },
                        "dosyaNo": format!("2025/{}", 1000 + (sayfa - 1) * 100 + i), "dosyaId": format!("u{i}"), "dosyaTurKodu": if i % 2 == 0 { 35 } else { 1 },
                        "dosyaTurKoduAciklama": if i % 2 == 0 { "İcra Dosyası" } else { "Talimat Dosyası" }, "dosyaDurumuAciklama": "Açık",
                        "dosyaAcilisTarihiStr": "2025-04-30 00:16:10", "takipTurAciklamasi": "iLAMSIZ", "takipYoluAciklamasi": "Kambiyo Senetlerine Mahsus Haciz Yolu",
                        "tarafRolu": "ALACAKLI", "guncelKisiKurumId": 218681751, "dayanakBelgeZorunlumu": false});
                    json!({"sorgulamaTuru": "İCRA DOSYASI", "sorguSonucu": true, "sorguSonucDVO": (0..n).map(satir).collect::<Vec<_>>()})
                }
                FIRMA => {
                    h.fetch_sub(1, Ordering::SeqCst);
                    let r = |unvan: &str, mersis: &str, tur: &str, ort: &str, yetki: &str| json!({"firmaUnvani": unvan, "mersisNo": mersis, "tur": tur,
                        "ortaklikTuru": ort, "aktifPasif": "Aktif", "tescilDurumu": "TescilEdilmis", "merkezSube": "Merkez", "tCKimlikNo": "22222222220",
                        "adi": "AYŞE", "soyadi": "SORGU", "pasaportNo": "", "baslangicTarihi": "31.12.2024", "bitisTarihi": "", "yetkiSuresi": yetki});
                    json!({"sorguSonucu": true, "hasData": false, "sorguSonucDVO": {"data": {"durum": true, "liste": [
                        r("AK YEDEK PARÇA LİMİTED ŞİRKETİ", "0011101802100001", "ORTAK", "GERÇEK ORTAK", ""),
                        r("AK YEDEK PARÇA LİMİTED ŞİRKETİ", "0011101802100001", "TEMSILCI", "Müdür", "Aksi karar alınıncaya kadar"),
                        r("ZERAX METAL LİMİTED ŞİRKETİ", "0997187183700001", "TEMSILCI", "Müdür", "Aksi karar alınıncaya kadar")]},
                        "metadata": {"FMTY": "SUCCESS"}}})
                }
                TAKBIS => {
                    h.fetch_sub(1, Ordering::SeqCst);
                    json!({"sorguSonucDVO": [{"tasinmazDVO": {"tasinmazId": 79237295, "il": "TRABZON", "ilce": "AKÇAABAT", "kurum": "Akçaabat",
                        "mahalle": "DÜRBİNAR M", "nitelik": "ARSA", "ada": "160", "parsel": "11", "yuzolcum": 94.33,
                        "tesisIslem": {"islemTanimAd": "Yenileme", "yevmiye": {"tarih": "2012-10-31T14:11:12.867", "yevmiyeNo": 5514}}}}],
                        "sorguSonucu": true, "hasError": false})
                }
                HISSE => json!({"hisseList": [{"hisseId": 533929891, "pay": "371,000", "payda": "25344,000", "hisseTip": "Istirak",
                    "malik": {"malikOzetBilgi": "(SN:1) AYŞE SORGU KN:22222222220", "malikTip": "GercekKisi"}, "tasinmazId": 79237295,
                    "tesisIslem": {"islemTanimAd": "İntikal", "baslamaSekilAd": "Veraset (Mirasçılık) Belgesi İle",
                                   "yevmiye": {"tarih": "2020-08-26T14:42:34.537", "yevmiyeNo": 9044}}}]}),
                TAKYIDAT => json!({"serhList": [
                    {"serhBeyanTip": "Serh", "sablon": "Haciz", "tapuBolum": "ZeminHisse", "baslamaTarih": "2026-02-01T00:00",
                     "cumle": "Haciz : Akçaabat Vergi Dairesi Müdürlüğü nin 01/02/2026 tarih 2026/55 sayılı yazısı"},
                    {"serhBeyanTip": "Serh", "sablon": "İcrai Haciz", "tapuBolum": "ZeminHisse", "baslamaTarih": "2023-10-25T00:00",
                     "cumle": "İcrai Haciz : İzmir 20. İcra Dairesi nin 25/10/2023 tarih 2022/9007 sayılı Haciz Yazısı"},
                    {"serhBeyanTip": "Serh", "sablon": "İcrai Haciz", "tapuBolum": "ZeminHisse", "baslamaTarih": "2026-10-23T00:00",
                     "cumle": "İcrai Haciz : Sorgu 1. İcra Dairesi nin 22/10/2026 tarih 2026/301 sayılı Haciz Yazısı"},
                    {"serhBeyanTip": "Beyan", "sablon": "2942 Sayılı Kamulaştırma Kanununun 7. Maddesine Göre Belirtme", "tapuBolum": "Zemin",
                     "baslamaTarih": "2019-08-29T00:00", "cumle": "Kamulaştırma belirtmesi"}]}),
                _ => return Err(format!("beklenmeyen uç: {uc}")),
            }))
        }))
    };
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let calistir = |istek: SorguIstegi| {
        let t = Tarama::new(Mod::Dosya, Kapsam::default());
        let u = yeni_uyap();
        let mut uid = "uyap-d".to_string();
        let r = rt.block_on(sorgu_adimi(&t, &u, d, &mut uid, "Sorgu 1. İcra Dairesi 2026/301", &istek));
        let rapor = t.inner.lock().unwrap().rapor.clone();
        (u, r, rapor)
    };
    let istek = |tekrar: bool| SorguIstegi { borclular: vec![ayse, mehmet, pasif], turler: vec!["banka".into()], tekrar, sgk_alt: vec![], il: None, ..Default::default() };
    // 1) Yalnız aktif ve takibi kesinleşmiş borçlu sorgulanır; hak önce / sonra okunur; UYAP banka listesi alınır.
    let (u, r, rapor) = calistir(istek(false));
    r.unwrap();
    assert_eq!(u.say(BANKA), 1, "{:?}", u.cagrilar.lock().unwrap());
    assert!(u.cagrilar.lock().unwrap().iter().any(|(uc, g)| uc == BANKA && g["kisiKurumId"] == 111 && g["dosyaId"] == "uyap-d"));
    assert_eq!((u.say(BAKIYE), u.say(BANKA_PARAMS)), (2, 1));
    assert!(rapor.iter().any(|x| x.contains("MEHMET SORGU") && x.contains("kesinleşmiş görünmüyor")), "{rapor:?}");
    assert!(rapor.iter().any(|x| x.contains("PASİF SORGU") && x.contains("pasif")), "{rapor:?}");
    assert!(rapor.iter().any(|x| x.contains("2 banka") && x.contains("5→4")), "{rapor:?}");
    let s = c
        .query_one("SELECT durum, kalan_once, kalan_sonra, sonuc FROM borclu_sorgu WHERE borclu_id = $1 AND sorgu_turu = 'banka'", &[&ayse])
        .unwrap();
    assert_eq!((s.get::<_, String>(0), s.get::<_, Option<i32>>(1), s.get::<_, Option<i32>>(2)), ("var".into(), Some(5), Some(4)));
    assert!(s.get::<_, Value>(3)["sorguSonucDVO"][0].get("logo").is_none(), "logo saklanmaz");
    let kisi: Option<i64> = c.query_one("SELECT uyap_kisi_kurum_id FROM dosya_taraf WHERE id = $1", &[&ayse]).unwrap().get(0);
    assert_eq!(kisi, Some(111));
    let r = rehber_listesi(c).unwrap();
    let satir = |eft: i64| r["rehber"].as_array().unwrap().iter().find(|x| x["eft"] == eft).unwrap().clone();
    assert_eq!((satir(10)["uyap_banka_id"].as_i64(), satir(10)["durum"].as_str()), (Some(183262875), Some("bekliyor")));
    assert_eq!(satir(213)["durum"], "listede_yok");

    // 2) Bugün sorgulandı: yeniden sorulmaz (hak korunur); kesinleşme / hak okunur ama banka uç çağrılmaz.
    let (u, r, rapor) = calistir(istek(false));
    r.unwrap();
    assert_eq!(u.say(BANKA), 0);
    assert!(rapor.iter().any(|x| x.contains("bugün zaten sorgulandı")), "{rapor:?}");
    // 3) Hak 0: tekrar istense de sorgu atılmaz (ücretli sorguya girilmez).
    hak.store(0, Ordering::SeqCst);
    let (u, r, rapor) = calistir(istek(true));
    r.unwrap();
    assert_eq!(u.say(BANKA), 0);
    assert!(rapor.iter().any(|x| x.contains("hakkı bitti")), "{rapor:?}");
    // 4) Dosya pasif: UYAP'a hiç gidilmez.
    hak.store(5, Ordering::SeqCst);
    crate::icra_veri::islem_durumu_ata(c, d, IslemDurumu::Pasif, "", None).unwrap();
    let (u, r, rapor) = calistir(istek(true));
    r.unwrap();
    assert!(u.cagrilar.lock().unwrap().is_empty());
    assert!(rapor.iter().any(|x| x.contains("yalnız aktif dosyalar")), "{rapor:?}");
    crate::icra_veri::islem_durumu_ata(c, d, IslemDurumu::Aktif, "", None).unwrap();

    // Panel verisi: borçlular, işlem durumları, son banka sorgusu.
    let p = dosya_sorgulari(c, d).unwrap();
    let b = p["borclular"].as_array().unwrap().iter().find(|x| x["bag"] == ayse).unwrap().clone();
    assert_eq!((b["son"]["banka"]["durum"].as_str(), b["son"]["banka"]["bugun"].as_bool()), (Some("var"), Some(true)));
    assert_eq!(b["son"]["banka"]["bankalar"][0]["uyap_adi"], "TÜRKİYE CUMHURİYETİ ZİRAAT BANKASI ANONİM ŞİRKETİ");
    assert_eq!(b["son"]["banka"]["bankalar"][1]["rehber"], "listede_yok");
    let pb = p["borclular"].as_array().unwrap().iter().find(|x| x["bag"] == pasif).unwrap().clone();
    assert_eq!((pb["islem_durumu"].as_str(), pb["islem_notu"].as_str()), (Some("pasif"), Some("vefat")));

    // Rehber kararı: başka banka seçilir / listede yok onaylanır; geçersiz banka reddedilir.
    rehber_karari(c, 10, Some(183262875), false).unwrap();
    rehber_karari(c, 213, None, true).unwrap();
    assert!(rehber_karari(c, 10, Some(1), false).is_err());
    assert!(rehber_karari(c, 10, None, false).is_err());
    let r = rehber_listesi(c).unwrap();
    assert!(r["rehber"].as_array().unwrap().iter().all(|x| x["durum"] != "bekliyor"));
    rehberi_esle(c).unwrap();
    assert_eq!(rehber_listesi(c).unwrap()["rehber"], r["rehber"], "onaylanan eşleşmeye dokunulmaz");

    // 5) Araç ve tapu: hak araçta her sorguda, tapuda taşınmaz bulununca düşer; ayrıntılar (mahrumiyet, plaka, hisse,
    //    takyidat) hak düşürmez.
    hak.store(5, Ordering::SeqCst);
    let (u, r, rapor) = calistir(SorguIstegi { borclular: vec![ayse], turler: vec!["arac".into(), "tapu".into()], tekrar: false, sgk_alt: vec![], il: None, ..Default::default() });
    r.unwrap();
    assert_eq!((u.say(EGM), u.say(MAHRUMIYET), u.say(TAKBIS), u.say(HISSE), u.say(TAKYIDAT)), (1, 1, 1, 1, 1), "{:?}", u.cagrilar.lock().unwrap());
    assert_eq!(u.say(crate::icra_kesinlestirme::TALEP_HAZIRLA), 1, "plaka için talep evrakı yalnız hazırlanır");
    assert_eq!(u.say(crate::icra_kesinlestirme::TALEP_GONDER), 0, "talep gönderilmez");
    assert!(rapor.iter().any(|x| x.contains("arac — 1 araç") && x.contains("5→4")), "{rapor:?}");
    assert!(rapor.iter().any(|x| x.contains("tapu — 1 taşınmaz, 1 hisse") && x.contains("4→3")), "{rapor:?}");
    assert_eq!(u.say(BAKIYE), 3, "hak zinciri: başta bir kez, sonra her sorgunun (ve ayrıntılarının) ardından birer kez");
    let p = dosya_sorgulari(c, d).unwrap();
    let b = p["borclular"].as_array().unwrap().iter().find(|x| x["bag"] == ayse).unwrap().clone();
    let arac = &b["son"]["arac"]["araclar"][0];
    assert_eq!((arac["plaka"].as_str(), arac["plaka_maskeli"].as_str()), (Some("35KE8431"), Some("35****31")));
    // Önde: rehin (2024); 2011 icra haczi düşmüş → sıramız 2.
    assert_eq!((arac["sira"].as_i64(), arac["rehin"].as_i64(), arac["icra_dusmus"].as_i64(), arac["bizim_haciz"].as_str()), (Some(2), Some(1), Some(1), Some("21.10.2026")));
    assert_eq!(arac["egm_hata"], "EGM ile baglanti kurulamadi.");
    assert_eq!((arac["otopark"].as_array().unwrap().len(), arac["serhler"].as_array().unwrap().len()), (1, 3));
    let tasinmaz = &b["son"]["tapu"]["tasinmazlar"][0];
    assert_eq!((tasinmaz["ada"].as_str(), tasinmaz["parsel"].as_str(), tasinmaz["yuzolcum"].as_f64()), (Some("160"), Some("11"), Some(94.33)));
    let hisse = &tasinmaz["hisseler"][0];
    assert_eq!((hisse["elbirligi"].as_bool(), hisse["edinme_islem"].as_str(), hisse["edinme_tarihi"].as_str()), (Some(true), Some("İntikal"), Some("26.08.2020")));
    // Vergi dairesi kamu haczi adayı (karar yok → icra gibi; 2026 → geçerli, önde); 2023 haczi düşmüş; kamulaştırma uyarısı.
    assert_eq!((hisse["sira"].as_i64(), hisse["kamu_aday"].as_i64(), hisse["icra_dusmus"].as_i64(), hisse["kamulastirma"].as_bool()), (Some(2), Some(1), Some(1), Some(true)));
    let bizim = hisse["serhler"].as_array().unwrap().iter().find(|x| x["bizim"] == true).unwrap().clone();
    assert_eq!((bizim["fark_gun"].as_i64(), bizim["islenme"].as_str()), (Some(1), Some("23.10.2026")), "yazı ile işlenme farkı");
    // Kurum kararı: vergi dairesi kamu → sınıf kamu, sıra yine 2 (kamu da önde); "değil" deyince icra.
    let adaylar = crate::sorgu_varlik::kamu_adaylari(c).unwrap();
    let anahtar = adaylar.as_array().unwrap().iter().find(|x| x["ad"] == "Akçaabat Vergi Dairesi Müdürlüğü").unwrap()["anahtar"].as_str().unwrap().to_string();
    assert_eq!(crate::sorgu_varlik::kamu_karari(c, &anahtar, true).unwrap(), 1);
    let h2 = dosya_sorgulari(c, d).unwrap()["borclular"].as_array().unwrap().iter().find(|x| x["bag"] == ayse).unwrap()["son"]["tapu"]["tasinmazlar"][0]["hisseler"][0].clone();
    assert_eq!((h2["kamu"].as_i64(), h2["kamu_aday"].as_i64(), h2["sira"].as_i64()), (Some(1), Some(0), Some(2)));
    assert!(crate::sorgu_varlik::kamu_karari(c, "yok-boyle", true).is_err());
    // Yeni sorguda karar kendiliğinden uygulanır (aday olmaz).
    let b2 = crate::sorgu_varlik::baglam_oku(c, d).unwrap();
    assert_eq!(b2.kamu.get(&anahtar), Some(&true));

    // 6) SGK sorgusu: seçilen 7 alt sorgu; hak yalnız başta / sonda okunur ve düşmez. Veriler alt sorgu başına ayrı.
    hak.store(5, Ordering::SeqCst);
    let butun: Vec<String> = crate::sorgu_sgk::ALT_SORGULAR.iter().map(|a| a.0.to_string()).collect();
    let (u, r, rapor) = calistir(SorguIstegi { borclular: vec![ayse], turler: vec!["sgk".into()], tekrar: false, sgk_alt: butun.clone(), il: None, ..Default::default() });
    r.unwrap();
    for (_, uc, _, _) in crate::sorgu_sgk::ALT_SORGULAR {
        assert_eq!(u.say(uc), 1, "{uc}");
    }
    assert_eq!((u.say(BAKIYE), u.say(crate::sorgu_sgk::SGK_HACIZ)), (2, 0), "SGK alt sorgularında hak yalnız başta ve sonda");
    assert!(rapor.iter().any(|x| x.contains("SGK — 7 alt sorgu") && x.contains("SSK Çalışanı") && x.contains("5→5")), "{rapor:?}");
    let alt: Vec<(String, String)> = c
        .query("SELECT a.alt_tur, a.durum FROM sorgu_sgk_alt a JOIN borclu_sorgu s ON s.id = a.sorgu_id WHERE s.borclu_id = $1 ORDER BY a.id", &[&ayse])
        .unwrap()
        .iter()
        .map(|r| (r.get(0), r.get(1)))
        .collect();
    assert_eq!(alt.len(), 7);
    assert_eq!(alt.iter().filter(|x| x.1 == "var").count(), 4, "{alt:?}");
    let p = dosya_sorgulari(c, d).unwrap();
    let b = p["borclular"].as_array().unwrap().iter().find(|x| x["bag"] == ayse).unwrap().clone();
    let altlar = b["son"]["sgk"]["altlar"].as_array().unwrap().clone();
    let bul = |kod: &str| altlar.iter().find(|x| x["alt"] == kod).unwrap().clone();
    assert_eq!(bul("ssk_calisan")["kayitlar"][0]["asil_isveren"], "İŞBİR SÜNGER SANAYİ ANONİM ŞİRKETİ.");
    assert_eq!(bul("bagkur_calisan")["kayitlar"][0]["terk"], "03.04.2026");
    assert_eq!(bul("isyeri")["kayitlar"].as_array().unwrap().len(), 2);
    assert_eq!(bul("isyeri")["kayitlar"][0]["yoneticiler"][0]["gorev"], "İŞVEREN");
    // Dosya penceresinin ayrıntı tabloları için tablodaki bütün alanlar döner (30.11.2026).
    assert!(bul("isyeri")["yetkililer"].is_array() && bul("isyeri")["kayitlar"][0].get("yeni_sube").is_some());
    assert!(["tckn", "dogum_tarihi", "dogum_yeri", "baba", "ana", "referans"].iter().all(|a| bul("isyeri")["kayitlar"][0]["yoneticiler"][0].get(*a).is_some()));
    assert!(["isveren_kimlik", "asil_adres", "asil_sicil"].iter().all(|a| bul("ssk_calisan")["kayitlar"][0].get(*a).is_some()));
    assert!(["ek_odeme", "saglik_kesintisi", "katsayi", "tahsis_il", "periyot", "derece_kademe", "banka_il"].iter().all(|a| bul("kamu_emekli")["kayitlar"][0].get(*a).is_some()));
    assert!(bul("ssk_calisan")["sorgu_tarihi"].is_string());
    assert_eq!((bul("kamu_emekli")["kayitlar"][0]["banka"].as_str(), bul("ssk_emekli")["durum"].as_str()), (Some("ZİRAAT"), Some("yok")));
    // İşveren rehberi: alt işveren + asıl işveren; dosyaya taraf eklenmez.
    let isv = b["isverenler"].as_array().unwrap().clone();
    assert_eq!(isv.len(), 1, "{isv:?}");
    assert_eq!((isv[0]["unvan"].as_str(), isv[0]["vergi"].as_str(), isv[0]["araci"].as_str(), isv[0]["asil_isveren"].as_str()),
               (Some("ERER MÜT.DANŞ.GIDA LTD.ŞTİ."), Some("3540306642"), Some("Alt İşveren"), Some("İŞBİR SÜNGER SANAYİ ANONİM ŞİRKETİ.")));
    let taraf_sayisi: i64 = c.query_one("SELECT count(*) FROM dosya_taraf WHERE dosya_id = $1", &[&d]).unwrap().get(0);
    assert_eq!(taraf_sayisi, 4, "işveren dosyaya taraf olarak eklenmez");
    // Maaş haczi (maas_haczi.rs): borçlunun işvereni, bu dosyada maaş haczi adımı yok → gönderilmedi; talep cümlesi hazır.
    let mh = crate::maas_haczi::dosya_maas(c, d, chrono::NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()).unwrap();
    let mb = mh["borclular"].as_array().unwrap().iter().find(|x| x["bag"] == ayse).unwrap().clone();
    let mi = &mb["isverenler"][0];
    assert_eq!((mi["unvan"].as_str(), mi["durum"].as_str(), mi["kamu"].as_bool()), (Some("ERER MÜT.DANŞ.GIDA LTD.ŞTİ."), Some("gonderilmedi"), Some(false)), "{mh}");
    assert!(mi["talep_metni"].as_str().unwrap().starts_with("ERER MÜT.DANŞ.GIDA LTD.ŞTİ. ' de Çalışan Özel durumuna göre"), "{mi}");
    assert_eq!(mi["asil_unvan"], "İŞBİR SÜNGER SANAYİ ANONİM ŞİRKETİ.");
    // Aynı sorgu yeniden: işveren tekrarlanmaz, son görülme güncellenir.
    let (_, r, _) = calistir(SorguIstegi { borclular: vec![ayse], turler: vec!["sgk".into()], tekrar: false, sgk_alt: vec!["ssk_calisan".into()], il: None, ..Default::default() });
    r.unwrap();
    let n: i64 = c.query_one("SELECT count(*) FROM isveren WHERE vergi_no IN ('3540306642', '4810071142')", &[]).unwrap().get(0);
    assert_eq!(n, 2);
    // 7) SGK Haciz: ayrı sorgu, 1 hak.
    let (u, r, rapor) = calistir(SorguIstegi { borclular: vec![ayse], turler: vec!["sgk_haciz".into()], tekrar: false, sgk_alt: vec![], il: None, ..Default::default() });
    r.unwrap();
    assert_eq!(u.say(crate::sorgu_sgk::SGK_HACIZ), 1);
    assert!(rapor.iter().any(|x| x.contains("3 kayıt türü, 2 tanesinde talep eklenebilir") && x.contains("5→4")), "{rapor:?}");
    let k = dosya_sorgulari(c, d).unwrap()["borclular"].as_array().unwrap().iter().find(|x| x["bag"] == ayse).unwrap()["son"]["sgk_haciz"]["kayitlar"].clone();
    assert_eq!(k.as_array().unwrap().iter().filter(|x| x["talep"] == true).count(), 2);
    assert!(istek_coz(&json!({"borclular": [1], "turler": ["sgk"]})).is_err(), "alt sorgu seçilmeden SGK yok");

    // 8) Posta çeki: 1 hak; boş satır "hesap bilgisi boş", dolu satır hesap + başkasının haczi.
    let (u, r, rapor) = calistir(SorguIstegi { borclular: vec![ayse], turler: vec!["posta_ceki".into()], tekrar: false, sgk_alt: vec![], il: None, ..Default::default() });
    r.unwrap();
    assert_eq!(u.say(POSTA_CEKI), 1);
    assert!(rapor.iter().any(|x| x.contains("posta_ceki — 1 posta çeki hesabı") && x.contains("4→3")), "{rapor:?}");
    let h = dosya_sorgulari(c, d).unwrap()["borclular"].as_array().unwrap().iter().find(|x| x["bag"] == ayse).unwrap()["son"]["posta_ceki"]["hesaplar"].clone();
    assert_eq!(h[0]["bakiye"].as_f64(), Some(0.0), "0 TL bakiye de saklanır");
    assert_eq!((h[0]["bos"].as_bool(), h[1]["bos"].as_bool(), h[1]["sube"].as_str(), h[1]["bakiye"].as_f64()), (Some(true), Some(false), Some("KONAK"), Some(1250.5)));
    assert_eq!((h[1]["haciz_koyan"].as_str(), h[1]["haciz_tarihi"].as_str(), h[1]["haciz_tutar"].as_f64()), (Some("İzmir 9. İcra Dairesi"), Some("01.03.2026"), Some(900.0)));
    let dogum: Option<chrono::NaiveDate> = c.query_one("SELECT dogum_tarihi FROM sorgu_posta_ceki WHERE hesap_bilgisi_bos ORDER BY id DESC LIMIT 1", &[]).unwrap().get(0);
    assert_eq!(dogum, chrono::NaiveDate::from_ymd_opt(1983, 4, 25));

    // 9) Firma: 2 şirket, birinde ortak + müdür, ötekinde yalnız müdür; rehber MERSİS ile tekil, sorgu tekrarlanınca çoğalmaz.
    for _ in 0..2 {
        hak.store(5, Ordering::SeqCst);
        let (u, r, rapor) = calistir(SorguIstegi { borclular: vec![ayse], turler: vec!["firma".into()], tekrar: true, sgk_alt: vec![], il: None, ..Default::default() });
        r.unwrap();
        assert_eq!(u.say(FIRMA), 1);
        assert!(rapor.iter().any(|x| x.contains("firma — 2 şirket; ortak olduğu: 1") && x.contains("5→4")), "{rapor:?}");
    }
    let b = dosya_sorgulari(c, d).unwrap()["borclular"].as_array().unwrap().iter().find(|x| x["bag"] == ayse).unwrap().clone();
    let sk = b["son"]["firma"]["sirketler"].as_array().unwrap().clone();
    assert_eq!(sk.len(), 2);
    assert_eq!((sk[0]["mersis"].as_str(), sk[0]["roller"].as_array().unwrap().len()), (Some("0011101802100001"), 2));
    assert_eq!(sk[0]["roller"][1]["yetki"], "Aksi karar alınıncaya kadar");
    let rehber = b["sirketler"].as_array().unwrap().clone();
    assert_eq!(rehber.len(), 2, "{rehber:?}");
    let ak = rehber.iter().find(|x| x["mersis"] == "0011101802100001").unwrap();
    assert_eq!((ak["ortak"].as_bool(), ak["baslangic"].as_str()), (Some(true), Some("31.12.2024")));
    assert_eq!(rehber.iter().find(|x| x["mersis"] == "0997187183700001").unwrap()["ortak"], false, "yalnız müdür: ortak değil");
    let n: i64 = c.query_one("SELECT count(*) FROM sirket WHERE mersis_no IN ('0011101802100001', '0997187183700001')", &[]).unwrap().get(0);
    assert_eq!(n, 2);
    let n: i64 = c.query_one("SELECT count(*) FROM borclu_sirket bs JOIN sirket s ON s.id = bs.sirket_id WHERE s.mersis_no = '0011101802100001'", &[]).unwrap().get(0);
    assert_eq!(n, 2, "rol başına bir bağ, tekrarda çoğalmaz");

    // 10) MERNİS: geçmişe yazılır; borclu_mernis'te 21/2 sonucu korunur; öbür sorgular gibi aynı gün ikinci sorgu iki tıkla.
    c.execute(
        "INSERT INTO borclu_mernis (dosyataraf_id, adres, kategori, teblig_adresi, aciklama, zaman) VALUES ($1, 'ESKİ ADRES', 'uygun', 'ZARF ADRESİ', 'x', now() - interval '60 days')
         ON CONFLICT (dosyataraf_id) DO UPDATE SET adres = 'ESKİ ADRES', kategori = 'uygun', teblig_adresi = 'ZARF ADRESİ', zaman = now() - interval '60 days'",
        &[&ayse],
    )
    .unwrap();
    hak.store(5, Ordering::SeqCst);
    let (u, r, rapor) = calistir(SorguIstegi { borclular: vec![ayse], turler: vec!["mernis".into()], tekrar: false, sgk_alt: vec![], il: None, ..Default::default() });
    r.unwrap();
    assert_eq!(u.say(crate::icra_mernis::MERNIS_SORGUSU), 1, "kayıtlı eski adres olsa da sorulur");
    assert!(rapor.iter().any(|x| x.contains("mernis — Ataşehir 8213 Sk. No:19 İç Kapı No:3 Çiğli/ İzmir")), "{rapor:?}");
    let m = c.query_one("SELECT adres, kategori, teblig_adresi FROM borclu_mernis WHERE dosyataraf_id = $1", &[&ayse]).unwrap();
    assert_eq!((m.get::<_, String>(0).starts_with("Ataşehir"), m.get::<_, String>(1), m.get::<_, String>(2)), (true, "uygun".into(), "ZARF ADRESİ".into()),
               "21/2 karşılaştırması korunur");
    let ham: Option<Value> = c.query_one("SELECT adres_ham FROM sorgu_mernis ORDER BY id DESC LIMIT 1", &[]).unwrap().get(0);
    assert_eq!(ham.unwrap()["beyanTarihi"], "01.02.2024");
    let (u, r, rapor) = calistir(SorguIstegi { borclular: vec![ayse], turler: vec!["mernis".into()], tekrar: false, sgk_alt: vec![], il: None, ..Default::default() });
    r.unwrap();
    assert_eq!(u.say(crate::icra_mernis::MERNIS_SORGUSU), 0);
    assert!(rapor.iter().any(|x| x.contains("bugün zaten sorgulandı")), "{rapor:?}");
    let (u, r, _) = calistir(SorguIstegi { borclular: vec![ayse], turler: vec!["mernis".into()], tekrar: true, sgk_alt: vec![], il: None, ..Default::default() });
    r.unwrap();
    assert_eq!(u.say(crate::icra_mernis::MERNIS_SORGUSU), 1, "iki tıkla yeniden sorulur");
    let b = dosya_sorgulari(c, d).unwrap()["borclular"].as_array().unwrap().iter().find(|x| x["bag"] == ayse).unwrap().clone();
    assert_eq!(b["son"]["mernis"]["adres"].as_str().map(|x| x.starts_with("Ataşehir")), Some(true));

    // 11) İcra Dosyası: 100'erlik sayfalar (100 + 2 = 102 dosya); ilk sayfa 1 hak, ikinci sayfa düşürmez; rehber tekil.
    hak.store(5, Ordering::SeqCst);
    let (u, r, rapor) = calistir(SorguIstegi { borclular: vec![ayse], turler: vec!["icra_dosyasi".into()], tekrar: true, ..Default::default() });
    r.unwrap();
    assert_eq!(u.say(ICRA_DOSYASI), 2, "ikinci sayfa da istenir, aynı sayfa yinelenmez");
    assert!(u.cagrilar.lock().unwrap().iter().filter(|(uc, _)| uc == ICRA_DOSYASI).all(|(_, g)| g.get("il").is_none()), "kişi borçluda il gönderilmez");
    assert!(rapor.iter().any(|x| x.contains("icra_dosyasi — 102 dosya, 102 açık") && x.contains("5→4")), "{rapor:?}");
    let b = dosya_sorgulari(c, d).unwrap()["borclular"].as_array().unwrap().iter().find(|x| x["bag"] == ayse).unwrap().clone();
    assert_eq!(b["son"]["icra_dosyasi"]["dosyalar"].as_array().unwrap().len(), 102);
    assert_eq!((b["son"]["icra_dosyasi"]["dosyalar"][0]["acilis"].as_str(), b["kurum"].as_bool()), (Some("30.04.2025"), Some(false)));
    let n: i64 = c.query_one("SELECT count(*) FROM borclu_alacakli_dosya a JOIN dosya_taraf x ON x.taraf_id = a.taraf_id WHERE x.id = $1", &[&ayse]).unwrap().get(0);
    assert_eq!(n, 102);
    hak.store(5, Ordering::SeqCst);
    let (_, r, _) = calistir(SorguIstegi { borclular: vec![ayse], turler: vec!["icra_dosyasi".into()], tekrar: true, ..Default::default() });
    r.unwrap();
    let n2: i64 = c.query_one("SELECT count(*) FROM borclu_alacakli_dosya a JOIN dosya_taraf x ON x.taraf_id = a.taraf_id WHERE x.id = $1", &[&ayse]).unwrap().get(0);
    assert_eq!(n2, 102, "rehber tekrarlanan sorguda çoğalmaz");
    assert_eq!(b["alacakli_dosyalar"].as_array().unwrap().len(), 102);
    // Alacaklı vekili olmadığımız (işaretlere göre) dosyada sorgu atılmaz.
    c.execute("UPDATE dosya_taraf SET bizim_vekil = true WHERE id = $1", &[&mehmet]).unwrap();
    let (u, r, rapor) = calistir(SorguIstegi { borclular: vec![ayse], turler: vec!["icra_dosyasi".into()], tekrar: true, ..Default::default() });
    r.unwrap();
    assert_eq!(u.say(ICRA_DOSYASI), 0);
    assert!(rapor.iter().any(|x| x.contains("alacaklı vekili değiliz")), "{rapor:?}");
    c.execute("UPDATE dosya_taraf SET bizim_vekil = false WHERE id = $1", &[&mehmet]).unwrap();

    // Haciz talebi ayarları.
    assert_eq!((haciz_ayarlari(c).unwrap()["banka_evrak"].as_str(), haciz_ayarlari(c).unwrap()["diger_borclular"].as_bool()), (Some("IHB"), Some(false)));
    haciz_ayarlari_yaz(c, &json!({"banka_evrak": "MZK", "diger_borclular": true})).unwrap();
    let a = haciz_ayarlari(c).unwrap();
    assert_eq!((a["banka_evrak"].as_str(), a["diger_borclular"].as_bool()), (Some("MZK"), Some(true)));
    assert!(haciz_ayarlari_yaz(c, &json!({"banka_evrak": "X", "diger_borclular": true})).is_err());

    // 12) Tasarruf (29.11.2026). Ayşe'nin kesinleşmesi UYAP'tan okunmuş ve kimliği (111) kayıtlı: kesinleşen borçlu
    //     listesi yeniden okunmaz, sorgu kayıtlı kimlikle yapılır.
    const KES: &str = crate::icra_kesinlestirme::KESINLESEN_LISTESI;
    let posta = |borclular: Vec<i64>| SorguIstegi { borclular, turler: vec!["posta_ceki".into()], tekrar: true, ..Default::default() };
    hak.store(5, Ordering::SeqCst);
    let (u, r, rapor) = calistir(posta(vec![ayse]));
    let adim = r.unwrap();
    assert_eq!((u.say(KES), u.say(POSTA_CEKI), u.say(BAKIYE)), (0, 1, 2), "{:?}", u.cagrilar.lock().unwrap());
    assert!(u.cagrilar.lock().unwrap().iter().any(|(uc, g)| uc == POSTA_CEKI && g["kisiKurumId"] == 111));
    assert!(adim.liste_okunmadi && rapor.iter().any(|x| x.contains("yeniden okunmadı")), "{rapor:?}");
    // Kesinleşmesi kayıtlı olmayan borçlu da seçilirse liste okunur (hepsini birden tazeler).
    let (u, r, _) = calistir(posta(vec![ayse, mehmet]));
    assert!(!r.unwrap().liste_okunmadi);
    assert_eq!((u.say(KES), u.say(POSTA_CEKI)), (1, 1));
    // Kayıt eskidiyse (KAYITLI_KIMLIK_GUN) liste bir kez okunur ve tazelenir; sonraki gelişte yine okunmaz.
    c.execute("UPDATE dosya_taraf SET uyap_kesinlesme_zamani = now() - make_interval(days => $2) WHERE id = $1", &[&ayse, &(KAYITLI_KIMLIK_GUN + 1)]).unwrap();
    let (u, r, _) = calistir(posta(vec![ayse]));
    assert!(!r.unwrap().liste_okunmadi);
    assert_eq!(u.say(KES), 1, "süresi dolan kayıt tazelenir");
    let (u, r, _) = calistir(posta(vec![ayse]));
    assert!(r.unwrap().liste_okunmadi);
    assert_eq!(u.say(KES), 0);

    // 13) Kayıt eskimiş çıkarsa (liste okunmadan yapılan sorguyu UYAP reddeder) liste o an okunur.
    //     `listede`: kesinleşen listesindeki kimlik (None: borçlu listede yok). `gecerli`: sorgunun sonuç verdiği
    //     kimlik (None: UYAP her kimlikte hata verir).
    let eskimis = |listede: Option<i64>, gecerli: Option<i64>| {
        SahteUyap::yeni(Box::new(move |uc: &str, g: &Value| {
            Ok(Some(match uc {
                u if u == KES => match listede {
                    Some(k) => json!([{"guncelKisiKurumId": k, "tarafAdi": "AYŞE SORGU",
                        "kisiKurumBilgileriDVO": {"kisiTumDVO": {"adi": "AYŞE", "soyadi": "SORGU", "tcKimlikNo": "22222222220"}}}]),
                    None => json!([]),
                },
                BAKIYE => json!({"sorguKalanIslemSayisi": 5, "ucretsizSorguLimit": 5}),
                POSTA_CEKI if gecerli.is_some_and(|k| g["kisiKurumId"] == k) => json!({"sorguSonucu": false}),
                POSTA_CEKI | BANKA if listede.is_none() => json!({"errorCode": KESINLESMEMIS_KODU, "error": "Takip kesinleştirilmediği için sorgulama yapamazsınız."}),
                POSTA_CEKI => json!({"errorCode": "PRTL_GNL_1", "error": "Taraf bulunamadı."}),
                _ => return Err(format!("beklenmeyen uç: {uc}")),
            }))
        }))
    };
    let dene = |u: SahteUyap, istek: SorguIstegi| {
        let t = Tarama::new(Mod::Dosya, Kapsam::default());
        let mut uid = "uyap-d".to_string();
        let r = rt.block_on(sorgu_adimi(&t, &u, d, &mut uid, "Sorgu 1. İcra Dairesi 2026/301", &istek));
        let rapor = t.inner.lock().unwrap().rapor.clone();
        (u, r, rapor)
    };
    let son_posta = |c: &mut postgres::Client| -> String {
        c.query_one("SELECT durum FROM borclu_sorgu WHERE borclu_id = $1 AND sorgu_turu = 'posta_ceki' ORDER BY sorgulama_zamani DESC, id DESC LIMIT 1", &[&ayse])
            .unwrap()
            .get(0)
    };
    //     a) UYAP kimliği değişmiş (111 → 112): ilk sorgu hata verir; liste okunur, kimlik güncellenir, sorgu yeni
    //        kimlikle BİR kez yeniden denenir.
    let (u, r, rapor) = dene(eskimis(Some(112), Some(112)), posta(vec![ayse]));
    let adim = r.unwrap();
    let kimlikli = |u: &SahteUyap, k: i64| u.cagrilar.lock().unwrap().iter().filter(|(uc, g)| uc == POSTA_CEKI && g["kisiKurumId"] == k).count();
    assert_eq!((u.say(KES), kimlikli(&u, 111), kimlikli(&u, 112)), (1, 1, 1), "{:?}", u.cagrilar.lock().unwrap());
    assert!(!adim.liste_okunmadi && adim.atlanan.is_empty(), "{adim:?}");
    assert!(rapor.iter().any(|x| x.contains("UYAP kimliği değişmiş")), "{rapor:?}");
    assert_eq!(son_posta(c), "yok", "sonuç yeni kimlikle alınır");
    let kisi: Option<i64> = c.query_one("SELECT uyap_kisi_kurum_id FROM dosya_taraf WHERE id = $1", &[&ayse]).unwrap().get(0);
    assert_eq!(kisi, Some(112));
    //     b) Yeni kimlik kayıtlı: sonraki gelişte liste okunmaz. Hata kimlikten değilse (liste aynı kimliği verir) liste
    //        bir kez okunur, sorgu yeniden DENENMEZ; hata olduğu gibi kaydedilir.
    let (u, r, _) = dene(eskimis(Some(112), Some(112)), posta(vec![ayse]));
    assert!(r.unwrap().liste_okunmadi);
    assert_eq!((u.say(KES), u.say(POSTA_CEKI)), (0, 1), "kimlik geçerli: liste okunmaz");
    let (u, r, rapor) = dene(eskimis(Some(112), None), posta(vec![ayse]));
    let adim = r.unwrap();
    assert_eq!((u.say(KES), u.say(POSTA_CEKI)), (1, 1), "{:?}", u.cagrilar.lock().unwrap());
    assert!(!adim.liste_okunmadi && adim.atlanan.is_empty() && !rapor.iter().any(|x| x.contains("UYAP kimliği değişmiş")), "{rapor:?}");
    assert_eq!(son_posta(c), "hata");
    //     c) Kesinleşme kalkmış: UYAP sorguyu reddeder; liste okunur, borçlu kesinleşmemiş yazılır (Kesinleştirme
    //        sekmesindeki değer), kalan kalemlerine istek atılmaz.
    let (u, r, rapor) = dene(eskimis(None, None), SorguIstegi { borclular: vec![ayse], turler: vec!["posta_ceki".into(), "banka".into()], tekrar: true, ..Default::default() });
    let adim = r.unwrap();
    assert_eq!((u.say(KES), u.say(POSTA_CEKI), u.say(BANKA)), (1, 1, 0), "{:?}", u.cagrilar.lock().unwrap());
    assert!(adim.atlanan.iter().any(|a| a.0 == ayse && a.1.is_empty() && a.2.contains("kesinleşmiş görünmüyor")), "{adim:?}");
    assert!(rapor.iter().any(|x| x.contains("artık kesinleşmiş görünmüyor")), "{rapor:?}");
    let uk: Option<bool> = c.query_one("SELECT uyap_kesinlesti FROM dosya_taraf WHERE id = $1", &[&ayse]).unwrap().get(0);
    assert_eq!(uk, Some(false));
    // Sonraki senaryolar için eski hâl: Ayşe yeniden kesinleşmiş, kimliği 111.
    let (_, r, _) = calistir(posta(vec![ayse]));
    r.unwrap();
    let s = c.query_one("SELECT uyap_kesinlesti, uyap_kisi_kurum_id FROM dosya_taraf WHERE id = $1", &[&ayse]).unwrap();
    assert_eq!((s.get::<_, Option<bool>>(0), s.get::<_, Option<i64>>(1)), (Some(true), Some(111)));

    // 07.12.2026: MERNİS kesinleşme gerektirmez. Kesinleşmemiş Mehmet'in kimliği dosyanın borçlu listesinden alınır,
    // MERNİS sorulur; aynı istekteki banka kalemi "kesinleşmiş görünmüyor" diye atlanır (istek atılmaz).
    hak.store(5, Ordering::SeqCst);
    let (u, r, rapor) = calistir(SorguIstegi { borclular: vec![mehmet], turler: vec!["mernis".into(), "banka".into()], tekrar: true, ..Default::default() });
    let adim = r.unwrap();
    let cagri = u.cagrilar.lock().unwrap().clone();
    assert_eq!((u.say(crate::icra_guncelle::BORCLU_LISTESI), u.say(crate::icra_mernis::MERNIS_SORGUSU), u.say(BANKA)), (1, 1, 0), "{cagri:?}");
    assert!(cagri.iter().any(|(uc, g)| uc == crate::icra_mernis::MERNIS_SORGUSU && g["kisiKurumId"] == 222), "{cagri:?}");
    assert!(adim.atlanan.iter().any(|a| a.0 == mehmet && a.1 == "banka"), "{adim:?}");
    assert!(rapor.iter().any(|x| x.contains("MEHMET SORGU") && x.contains("kesinleşmiş görünmüyor, banka sorgulanmadı")), "{rapor:?}");
    let durum: String = c.query_one("SELECT durum FROM borclu_sorgu WHERE borclu_id = $1 AND sorgu_turu = 'mernis' ORDER BY id DESC LIMIT 1", &[&mehmet]).unwrap().get(0);
    assert_eq!(durum, "var");

    // 07.12.2026: kesinleşen listede yok ama borçlu bazındaki denetim "kesinleşmiş" diyor → sorgu yapılır; borçluya
    // kesinleşme, kimlik ve denetim işareti yazılır. Sonraki liste okuması onu "kesinleşmedi"ye çevirmez.
    denetim_kesin.store(true, Ordering::SeqCst);
    hak.store(5, Ordering::SeqCst);
    let (u, r, rapor) = calistir(SorguIstegi { borclular: vec![mehmet], turler: vec!["banka".into()], tekrar: true, ..Default::default() });
    r.unwrap();
    let cagri = u.cagrilar.lock().unwrap().clone();
    assert!(cagri.iter().any(|(uc, g)| uc == BANKA && g["kisiKurumId"] == 222), "{cagri:?}");
    assert!(rapor.iter().any(|x| x.contains("MEHMET SORGU") && x.contains("kesinleşme denetimi kesinleşmiş diyor")), "{rapor:?}");
    let s = c.query_one("SELECT uyap_kesinlesti, uyap_kisi_kurum_id, uyap_kesinlesme_denetim FROM dosya_taraf WHERE id = $1", &[&mehmet]).unwrap();
    assert_eq!((s.get::<_, Option<bool>>(0), s.get::<_, Option<i64>>(1), s.get::<_, Option<bool>>(2)), (Some(true), Some(222), Some(true)));
    let liste = vec![json!({"guncelKisiKurumId": 111, "tarafAdi": "AYŞE SORGU", "kisiKurumBilgileriDVO": {"kisiTumDVO": {"adi": "AYŞE", "soyadi": "SORGU", "tcKimlikNo": "22222222220"}}})];
    crate::icra_kesinlestirme::uyap_kesinlesmesini_yaz(c, d, &liste, chrono::Local::now().date_naive()).unwrap();
    let uk: Option<bool> = c.query_one("SELECT uyap_kesinlesti FROM dosya_taraf WHERE id = $1", &[&mehmet]).unwrap().get(0);
    assert_eq!(uk, Some(true), "denetimle kesinleşen borçlu liste okumasında geri dönmez");
}

/// İcra Dosyası sorgusu: 100'erlik sayfalar. İlk sayfa 1 hak; sonraki sayfaların hak düşürüp düşürmediği bilinmediği için
/// her sayfadan önce hak denetlenir, sonra okunur; düşerse durulur ve uyarılır. Bütün sayfalar tek kayıtta.
/// `once`: çağıranın bildiği kalan hak. Döner: son okunan kalan hak (hak zinciri). `sessiz`: rapora satır yazılmaz.
#[allow(clippy::too_many_arguments)]
async fn icra_dosyasi_adimi<U: Uyap>(
    t: &Tarama,
    u: &U,
    dosya: i64,
    uyap_id: &mut String,
    kisi: i64,
    b: &BizimBorclu,
    once: Option<i64>,
    il: Option<i64>,
    sessiz: bool,
) -> Result<(Option<i64>, bool), String> {
    let mut satirlar: Vec<Value> = Vec::new();
    let mut ilk: Option<Value> = None;
    let mut sonra = once;
    let mut sayfa: i64 = 1;
    loop {
        t.ind.iptal_kontrol()?;
        // Sonraki sayfalar: hak yoksa istenmez (ilk sayfanın hakkı çağıranda denetlendi).
        let hak_once = sonra;
        if sayfa > 1 && hak_once.unwrap_or(0) < 1 {
            t.uyari(format!("{}: sorgu hakkı kalmadığı için İcra Dosyası sonuçlarının {sayfa}. sayfası alınmadı", b.ad));
            break;
        }
        t.mesaj_yaz(format!("{}: İcra Dosyası sorgusu, sayfa {sayfa}…", b.ad));
        let mut g = json!({"kisiKurumId": kisi, "pageSize": ICRA_DOSYASI_SAYFA, "pageNumber": sayfa});
        if let Some(il) = il {
            g["il"] = json!(il);
        }
        let y = dosya_istegi_at(t, u, ICRA_DOSYASI, dosya, uyap_id, g).await?;
        let s = y.as_ref().map(icra_dosyasi_satirlari).unwrap_or_default();
        let n = s.len();
        satirlar.extend(s);
        if ilk.is_none() {
            ilk = y;
        }
        sonra = kalan_hak(&dosya_istegi_at(t, u, BAKIYE, dosya, uyap_id, json!({})).await?);
        if sayfa > 1 {
            if let (Some(h1), Some(h2)) = (hak_once, sonra) {
                if h2 < h1 {
                    t.uyari(format!("{}: İcra Dosyası sonuçlarının {sayfa}. sayfası sorgu hakkını {h1}→{h2} düşürdü; sonraki sayfalar alınmadı", b.ad));
                    break;
                }
            }
        }
        if n < ICRA_DOSYASI_SAYFA || sayfa >= ICRA_DOSYASI_EN_COK_SAYFA {
            break;
        }
        sayfa += 1;
    }
    let mut ham = ilk.clone();
    if let Some(h) = ham.as_mut().filter(|h| h.is_object()) {
        if !satirlar.is_empty() {
            h["sorguSonucDVO"] = Value::Array(satirlar.clone());
        }
        if let Some(il) = il {
            h["_il"] = json!(il);
        }
    }
    let (mut durum, mut hata_metni) = sonuc_coz("icra_dosyasi", &ilk);
    // "Alacaklı vekili değilsiniz" reddi borçlunun kimliğiyle ilgili değildir: kesinleşen borçlu listesi okutmaz.
    let mut vekil_reddi = false;
    if !satirlar.is_empty() {
        (durum, hata_metni) = ("var", String::new());
    } else if teb::tr_kucuk(&hata_metni).contains("alacakli vekili degil") {
        durum = "reddedildi";
        vekil_reddi = true;
    }
    let bag = b.bag;
    let hm = hata_metni.clone();
    vt(move |c| sorgu_kaydet(c, dosya, bag, "icra_dosyasi", durum, &hm, (once, sonra), &ham, &Ayrinti::Yok)).await?;
    if durum == "var" {
        // Bulunan dosyaların UYAP kimlikleri bu oturumda geçerli: alacak haczi talebi sorguyu yenilemeden kullanır.
        crate::alacak_haczi_gonder::sorgu_yapildi(dosya, bag);
    }
    let acik = satirlar.iter().filter(|r| teb::tr_kucuk(&teb::metin(r, "dosyaDurumuAciklama")).contains("acik")).count();
    let hak = match (once, sonra) {
        (Some(o), Some(s)) => format!(" (kalan hak {o}→{s})"),
        _ => String::new(),
    };
    let ozet = match durum {
        "var" => format!("{} dosya, {acik} açık", satirlar.len()),
        "yok" => "kayıt yok".into(),
        d => format!("{d}: {hata_metni}"),
    };
    if !sessiz {
        t.inner.lock().unwrap().rapor.push(format!(
            "{} {}: icra_dosyasi — {ozet}{hak}{}",
            if durum == "var" || durum == "yok" { "✔" } else { "⚠️" },
            b.ad,
            il.map(|i| format!(" [il {i}]")).unwrap_or_default()
        ));
    }
    t.inner.lock().unwrap().sorgu_yapilan += 1;
    Ok((sonra, durum == "hata" || (durum == "reddedildi" && !vekil_reddi)))
}

/// SGK sorgusu: seçilen alt sorgular sırayla; kalan hak grubun sonunda okunur (alt sorgular hak düşürmez; düşerse
/// uyarılır). Bütün alt sonuçlar tek `borclu_sorgu` kaydına (tür "sgk") bağlanır. `once`: çağıranın bildiği kalan hak
/// (en az 1 olduğu çağıranda denetlendi). Döner: son okunan kalan hak. `sessiz`: rapora satır yazılmaz.
#[allow(clippy::too_many_arguments)]
async fn sgk_adimi<U: Uyap>(
    t: &Tarama,
    u: &U,
    dosya: i64,
    uyap_id: &mut String,
    kisi: i64,
    b: &BizimBorclu,
    altlar: &[String],
    once: Option<i64>,
    sessiz: bool,
) -> Result<(Option<i64>, bool), String> {
    let rapor = |m: String| {
        if !sessiz {
            t.inner.lock().unwrap().rapor.push(m)
        }
    };
    let mut sonuclar: Vec<(String, Option<Value>)> = Vec::new();
    for (i, kod) in altlar.iter().enumerate() {
        t.ind.iptal_kontrol()?;
        let Some(&(_, uc, ad, _)) = crate::sorgu_sgk::alt_bul(kod) else { continue };
        t.mesaj_yaz(format!("{}: SGK — {ad} ({}/{})…", b.ad, i + 1, altlar.len()));
        let y = dosya_istegi_at(t, u, uc, dosya, uyap_id, json!({"kisiKurumId": kisi})).await?;
        sonuclar.push((kod.clone(), y));
    }
    let sonra = kalan_hak(&dosya_istegi_at(t, u, BAKIYE, dosya, uyap_id, json!({})).await?);
    if let (Some(o), Some(s)) = (once, sonra) {
        if s < o {
            t.uyari(format!("{}: SGK alt sorguları sorgu hakkını {o}→{s} düşürdü (beklenmiyordu)", b.ad));
        }
    }
    let durumlar: Vec<(&str, &str, String)> = sonuclar
        .iter()
        .map(|(k, v)| {
            let (d, m) = crate::sorgu_sgk::alt_sonucu(k, v);
            (crate::sorgu_sgk::alt_bul(k).map(|a| a.2).unwrap_or(""), d, m)
        })
        .collect();
    let durum = if durumlar.iter().any(|x| x.1 == "var") {
        "var"
    } else if durumlar.iter().any(|x| x.1 == "yok") {
        "yok"
    } else if durumlar.iter().all(|x| x.1 == "reddedildi") {
        "reddedildi"
    } else {
        "hata"
    };
    let hatalar = durumlar.iter().filter(|x| x.1 == "hata" || x.1 == "reddedildi").map(|x| format!("{}: {}", x.0, x.2)).collect::<Vec<_>>().join("; ");
    let kayitli: Vec<&str> = durumlar.iter().filter(|x| x.1 == "var").map(|x| x.0).collect();
    let (bag, hm) = (b.bag, hatalar.clone());
    vt(move |c| sorgu_kaydet(c, dosya, bag, "sgk", durum, &hm, (once, sonra), &None, &Ayrinti::Sgk(sonuclar))).await?;
    let hak = match (once, sonra) {
        (Some(o), Some(s)) => format!(" (kalan hak {o}→{s})"),
        _ => String::new(),
    };
    rapor(format!(
        "{} {}: SGK — {} alt sorgu; kayıt çıkan: {}{hak}{}",
        if durum == "var" || durum == "yok" { "✔" } else { "⚠️" },
        b.ad,
        durumlar.len(),
        if kayitli.is_empty() { "yok".to_string() } else { kayitli.join(", ") },
        if hatalar.is_empty() { String::new() } else { format!(" — sorun: {hatalar}") }
    ));
    t.inner.lock().unwrap().sorgu_yapilan += 1;
    Ok((sonra, durum == "hata" || durum == "reddedildi"))
}

/// Araç ayrıntıları: her araç için mahrumiyet + otopark; açık plaka araç haczi talep evrakı HAZIRLATILARAK okunur
/// (imza / gönderim yok; masrafsız). EGM sayfalıdır (50'şer): sonraki sayfaların hak düşürüp düşürmediği bilinmediği
/// için yalnız ilk sayfa alınır, fazlası uyarılır.
#[allow(clippy::too_many_arguments)]
async fn arac_ayrintilari<U: Uyap>(
    t: &Tarama,
    u: &U,
    dosya: i64,
    uyap_id: &mut String,
    kisi: i64,
    dosya_no: &str,
    borclu: &str,
    egm: &Value,
) -> Result<Vec<crate::sorgu_varlik::AracAyrinti>, String> {
    let (liste, sayisi) = crate::sorgu_varlik::araclar(egm);
    if let Some(n) = sayisi.filter(|n| *n as usize > liste.len()) {
        t.uyari(format!("{borclu}: {n} araçtan ilk {} tanesi alındı (sonraki sayfalar hak düşürebilir; istenmedi)", liste.len()));
    }
    let mut out = Vec::new();
    for (i, r) in liste.iter().enumerate() {
        t.ind.iptal_kontrol()?;
        t.mesaj_yaz(format!("{borclu}: araç {}/{} mahrumiyet bilgisi alınıyor…", i + 1, liste.len()));
        let mut a = crate::sorgu_varlik::AracAyrinti { arac: r.clone(), ..Default::default() };
        let govde = json!({"plaka": teb::metin(r, "plakaSifreli"), "kisiKurumId": kisi});
        match dosya_istegi_at(t, u, MAHRUMIYET, dosya, uyap_id, govde).await? {
            Some(v) if sayfa_gecersiz(&Some(v.clone())).is_none() => a.mahrumiyet = Some(v),
            v => a.hata = format!("Mahrumiyet bilgisi alınamadı ({})", crate::icra_kesinlestirme::neden(&v)),
        }
        out.push(a);
    }
    t.mesaj_yaz(format!("{borclu}: açık plakalar alınıyor (talep evrakı yalnız hazırlanır, gönderilmez)…"));
    match plakalar_al(u, uyap_id, kisi, dosya_no, &liste).await {
        Ok(p) => {
            for (i, a) in out.iter_mut().enumerate() {
                if let Some(x) = p.get(&(i + 1)) {
                    a.plaka = x.clone();
                }
            }
            if p.len() < out.len() {
                t.uyari(format!("{borclu}: {} aracın açık plakası okunamadı", out.len() - p.len()));
            }
        }
        Err(e) => t.uyari(format!("{borclu}: açık plaka alınamadı ({e})")),
    }
    Ok(out)
}

/// "Araç Haczi Talebi" evrakını bütün araçlar için tek seferde hazırlatır ve plakaları okur (sıra no → plaka).
async fn plakalar_al<U: Uyap>(u: &U, uyap_id: &str, kisi: i64, dosya_no: &str, araclar: &[Value]) -> Result<HashMap<usize, String>, String> {
    let turler = u.post(TALEP_LISTESI, json!({"dosyaId": uyap_id, "islemTuru": "haciz"})).await?;
    let tur = turler
        .as_ref()
        .and_then(Value::as_array)
        .and_then(|a| a.iter().find(|x| x["talepKodu"].as_i64() == Some(0) && teb::tr_kucuk(&teb::metin(x, "talepAdi")).contains("arac")))
        .cloned()
        .ok_or("UYAP'ın haciz talep listesinde “Araç Haczi Talebi” yok")?;
    let bilgiler: Vec<Value> = araclar
        .iter()
        .map(|r| {
            let mut n = tur.clone();
            n["sorguId"] = json!(0);
            n["plaka"] = json!(teb::metin(r, "plakaSifreli"));
            n["plakaYildizli"] = json!(teb::metin(r, "plaka"));
            n["hacizSerhi"] = json!(0);
            n["hacizSerhiText"] = json!("Haciz");
            n["masraf"] = tur["talepMasrafi"].clone();
            n["fields"] = json!([{"id": "plakaYildizli", "title": "Plaka"}, {"id": "hacizSerhiText", "title": "Şerh Tipi"}]);
            n["id"] = json!(0);
            n
        })
        .collect();
    let govde = json!({"dosyaId": uyap_id, "filename": dosya_no, "kisiKurumId": kisi,
                       "talepBilgileri": serde_json::to_string(&bilgiler).map_err(|e| e.to_string())?});
    let (st, bayt) = u.post_ham(crate::icra_kesinlestirme::TALEP_HAZIRLA, govde).await?;
    let x = String::from_utf8_lossy(&bayt);
    if st >= 400 || !x.contains("<template") {
        return Err(format!("UYAP talep evrakını hazırlamadı (HTTP {st})"));
    }
    Ok(crate::sorgu_varlik::plakalar_coz(&x))
}

/// Tapu ayrıntıları: her taşınmazın hisseleri, her hissenin takyidatı (hak düşmez).
async fn tapu_ayrintilari<U: Uyap>(
    t: &Tarama,
    u: &U,
    dosya: i64,
    uyap_id: &mut String,
    kisi: i64,
    borclu: &str,
    takbis: &Value,
) -> Result<Vec<crate::sorgu_varlik::TasinmazAyrinti>, String> {
    let liste = crate::sorgu_varlik::tasinmazlar(takbis);
    let mut out = Vec::new();
    for (i, r) in liste.iter().enumerate() {
        t.ind.iptal_kontrol()?;
        t.mesaj_yaz(format!("{borclu}: taşınmaz {}/{} hisse ve takyidatı alınıyor…", i + 1, liste.len()));
        let tid = r["tasinmazDVO"]["tasinmazId"].clone();
        let mut ta = crate::sorgu_varlik::TasinmazAyrinti { tasinmaz: r.clone(), ..Default::default() };
        match dosya_istegi_at(t, u, HISSE, dosya, uyap_id, json!({"tasinmazId": tid, "kisiKurumId": kisi})).await? {
            Some(v) if sayfa_gecersiz(&Some(v.clone())).is_none() => {
                for h in crate::sorgu_varlik::hisseler(&v) {
                    t.ind.iptal_kontrol()?;
                    let htid = if h["tasinmazId"].is_null() { tid.clone() } else { h["tasinmazId"].clone() };
                    let govde = json!({"tasinmazId": htid, "hisseId": h["hisseId"].clone(), "kisiKurumId": kisi});
                    let mut ha = crate::sorgu_varlik::HisseAyrinti { hisse: h, ..Default::default() };
                    match dosya_istegi_at(t, u, TAKYIDAT, dosya, uyap_id, govde).await? {
                        Some(v) if sayfa_gecersiz(&Some(v.clone())).is_none() => ha.takyidat = Some(v),
                        v => ha.hata = format!("Takyidat alınamadı ({})", crate::icra_kesinlestirme::neden(&v)),
                    }
                    ta.hisseler.push(ha);
                }
            }
            v => ta.hisse_hatasi = format!("Hisse bilgisi alınamadı ({})", crate::icra_kesinlestirme::neden(&v)),
        }
        out.push(ta);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn istek_cozulur() {
        assert_eq!(istek_coz(&Value::Null).unwrap(), None);
        let i = istek_coz(&json!({"borclular": [5, 7], "turler": ["banka"]})).unwrap().unwrap();
        assert_eq!((i.borclular, i.turler, i.tekrar), (vec![5, 7], vec!["banka".to_string()], false));
        assert!(istek_coz(&json!({"borclular": [], "turler": ["banka"]})).is_err());
        assert!(istek_coz(&json!({"borclular": [1], "turler": ["araba"]})).is_err());
        assert_eq!(istek_coz(&json!({"borclular": [1], "turler": ["arac", "tapu"]})).unwrap().unwrap().turler, vec!["arac", "tapu"]);
        assert_eq!(istek_coz(&json!({"borclular": [1], "turler": ["icra_dosyasi"], "il": 35})).unwrap().unwrap().il, Some(35));
        assert!(istek_coz(&json!({"borclular": [1], "turler": ["icra_dosyasi"], "il": 99})).is_err());
        assert!(istek_coz(&json!({"borclular": [-1], "turler": ["banka"]})).is_err());
    }

    #[test]
    fn hak_ve_sonuc() {
        assert_eq!(kalan_hak(&Some(json!({"sorguKalanIslemSayisi": 4, "ucretsizSorguLimit": 5}))), Some(4));
        assert_eq!(kalan_hak(&Some(json!({"sorguKalanIslemSayisi": "0"}))), Some(0));
        assert_eq!(kalan_hak(&Some(json!({"error": "x"}))), None);
        assert_eq!(kalan_hak(&None), None);
        let banka = json!({"sorguSonucu": true, "hasData": true, "sorguSonucDVO": [
            {"bankaAdi": "T.C. ZİRAAT BANKASI A.Ş.", "eftKodu": 10, "logo": [1, 2, 3], "logoBulunamadi": false},
            {"bankaUnvan": "AKBANK T.A.Ş.", "eftKodu": "46"}],
            "borcluBilgileri": {"kisiTumDVO": {"tcKimlikNo": "1***"}}, "sorguTarihi": "28/11/2026 09:56"});
        assert_eq!(sonuc_coz("banka", &Some(banka.clone())).0, "var");
        assert_eq!(banka_satirlari(&banka), vec![("T.C. ZİRAAT BANKASI A.Ş.".to_string(), Some(10)), ("AKBANK T.A.Ş.".to_string(), Some(46))]);
        let t = sonuc_temizle(&banka);
        assert!(t["sorguSonucDVO"][0].get("logo").is_none() && t.get("borcluBilgileri").is_none());
        assert_eq!(t["sorguSonucDVO"][0]["eftKodu"], 10);
        assert_eq!(sonuc_coz("banka", &Some(json!({"sorguSonucDVO": []}))).0, "yok");
        let red = json!({"errorCode": "PRTL_AVKT_10104", "error": "Borçlu hakkındaki icra takibi kesinleştirilmediği için sorgulama yapamazsınız. "});
        assert_eq!(sonuc_coz("banka", &Some(red)).0, "reddedildi");
        assert_eq!(sonuc_coz("banka", &Some(json!({"errorCode": "X", "error": "y"}))).0, "hata");
        assert_eq!(sonuc_coz("banka", &None).0, "hata");
    }

    #[test]
    fn kurumda_sgk_kisi_sorgulari_yapilmaz() {
        let butun: Vec<String> = crate::sorgu_sgk::ALT_SORGULAR.iter().map(|a| a.0.to_string()).collect();
        assert_eq!(sgk_alt_borcluya(&butun, false), butun, "kişide hepsi");
        assert_eq!(sgk_alt_borcluya(&butun, true), vec!["isyeri".to_string()], "kurumda yalnız iş yeri");
        assert!(sgk_alt_borcluya(&["ssk_calisan".into(), "bagkur_emekli".into()], true).is_empty(), "iş yeri seçilmemişse SGK atlanır");
    }

    #[test]
    fn firma_ozetlenir() {
        let r = |m: &str, tur: &str| json!({"mersisNo": m, "firmaUnvani": format!("F{m}"), "tur": tur});
        let v = json!({"sorguSonucDVO": {"data": {"liste": [r("1", "ORTAK"), r("1", "TEMSILCI"), r("2", "TEMSILCI")]}}});
        assert_eq!(firma_ozeti(&firma_satirlari(&v)), (2, 1));
        assert_eq!(sonuc_coz("firma", &Some(json!({"sorguSonucDVO": {"data": {"durum": true, "liste": []}}}))).0, "yok");
        assert_eq!(sonuc_coz("firma", &Some(v)).0, "var");
    }

    #[test]
    fn posta_ceki_cozulur() {
        assert_eq!(posta_gunu(&json!(19790808)), chrono::NaiveDate::from_ymd_opt(1979, 8, 8));
        assert_eq!(posta_gunu(&json!(0)), None);
        assert_eq!(posta_gunu(&json!("20260301")), chrono::NaiveDate::from_ymd_opt(2026, 3, 1));
        assert!(posta_bos_mu(&json!({"hesapSubeAd": "", "hesapBakiye": 0.0, "hacizKoyan": "", "hacizTutar": 0.0})));
        assert!(!posta_bos_mu(&json!({"hesapSubeAd": "KONAK", "hesapBakiye": 0.0})));
        assert!(!posta_bos_mu(&json!({"hesapBakiye": 5.0})));
        assert_eq!(sonuc_coz("posta_ceki", &Some(json!({"sorguSonucu": false}))).0, "yok", "alan yoksa kayıt yok");
        assert_eq!(sonuc_coz("posta_ceki", &Some(json!({"sorguSonucDVO": [{"ad": "A", "hesapBakiye": 0.0}]}))).0, "var", "boş satır da kayıt");
    }

    #[test]
    fn banka_adlari_eslenir() {
        let liste: Vec<(i64, String)> = [
            (183262875, "TÜRKİYE CUMHURİYETİ ZİRAAT BANKASI ANONİM ŞİRKETİ"), (165057828, "ZİRAAT KATILIM BANKASI ANONİM ŞİRKETİ"),
            (161240901, "TÜRKİYE HALK BANKASI ANONİM ŞİRKETİ GENEL MÜDÜRLÜĞÜ"), (27320427, "TÜRKİYE VAKIFLAR BANKASI TÜRK ANONİM ORTAKLIĞI"),
            (177453035, "AKBANK TÜRK ANONİM ŞİRKETİ"), (172648472, "ŞEKERBANK TÜRK ANONİM ŞİRKETİ"), (67026870, "ING BANK ANONİM ŞİRKETİ"),
            (76033411, "ALBARAKA TÜRK KATILIM BANKASI ANONİM ŞİRKETİ"), (58335369, "TÜRK EKONOMİ BANKASI ANONİM ŞİRKETİ"),
        ]
        .iter()
        .map(|(i, a)| (*i, a.to_string()))
        .collect();
        assert_eq!(banka_esle("T.C. ZİRAAT BANKASI A.Ş.", &liste), Some(183262875));
        assert_eq!(banka_esle("TÜRKİYE HALK BANKASI A.Ş.", &liste), Some(161240901));
        assert_eq!(banka_esle("TÜRKİYE VAKIFLAR BANKASI T.A.O.", &liste), Some(27320427));
        assert_eq!(banka_esle("AKBANK T.A.Ş.", &liste), Some(177453035));
        assert_eq!(banka_esle("ŞEKERBANK T.A.Ş.", &liste), Some(172648472));
        assert_eq!(banka_esle("ING BANK A.Ş.", &liste), Some(67026870));
        assert_eq!(banka_esle("ALBARAKA TÜRK KATILIM BANKASI A.Ş.", &liste), Some(76033411));
        assert_eq!(banka_esle("TÜRK EKONOMİ BANKASI A.Ş.", &liste), Some(58335369));
        assert_eq!(banka_esle("T.O.M. KATILIM BANKASI A.Ş.", &liste), None, "UYAP listesinde yok");
        assert_eq!(banka_esle("", &liste), None);
    }
}
