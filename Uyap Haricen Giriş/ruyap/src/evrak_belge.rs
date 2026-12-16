//! Evrak belgesi deposu ve "işe bağlı belge" (02.12.2026).
//!
//! Kullanıcı isteği: "işe tıkladığımızda işe bağlanmış belgenin açılmasını istiyorum … talep belgesinin üstünde tensip
//! zaptı varsa işi kontrol için dosyaya gitmek zorunda kalmasın … UYAP dosya penceresini aç, evrak sekmesini aç,
//! belgeleri tek tek tara derken çok fazla istek gidiyor".
//!
//! - UYAP'tan indirilen belgenin kendisi `evrak_belge`de durur (büronun bütün kullanıcıları için; bir daha istek yok).
//! - [`hedef_bul`]: işin isteği (evrak no / talep no / haciz kalemi, tensip mi) → hangi evrak. Talebin tensibi haciz
//!   zincirinden (`haciz_zincir.tensip_evrak_no`) gelir.
//! - [`adim`]: tek dosya işinin "belge" adımı. İstekler: evrak listesi 1 (sayfa başına) + gerekirse görüntüleme
//!   hazırlığı 1 + belge 1. Tensip henüz yoksa liste okunur ve iş durur (belge indirilmez). Ekinde kalem yazmayan
//!   tensip talebe ancak içi okununca bağlanır: talepten sonraki bağsız tensiplerden en çok [`BAGSIZ_TENSIP_SINIRI`]
//!   tanesi okunur.
//! - Görüntüleme: [`pdf`] belgeyi PDF'e çevirir (UDF → PDF bu bilgisayarda; UYAP'a gitmez).
//! - Liste hafızası (02.12.2026, kullanıcı onayı): dosyanın UYAP kimliği ve taze evrak listesi [`TAZE_SN`] saniye akılda
//!   tutulur; bu sürede aynı dosyada açılan başka belge yalnız 1 istekle gelir (arama, liste ve hazırlık yeniden
//!   yapılmaz). Tensip kontrolü ve "listeyi al" her zaman listeyi yeniden okur. Hafızadaki kimlikle belge alınamazsa
//!   hafıza silinir (oturum değişmiş olabilir).
//! - [`dosya_evraklari`]: dosya penceresinin "Belgeler" bölümü için kayıtlı evrak listesi (UYAP'a gitmez).

use std::collections::HashMap;
use std::io::{Cursor, Read, Write as _};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use base64::Engine as _;
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::evrak_toplu;
use crate::icra_guncelle::{vt, Tarama, Uyap};
use crate::icra_haciz_kayit as hk;
use crate::icra_kayit as kayit;

/// Dosyanın UYAP kimliği ve evrak listesi bu kadar saniye akılda tutulur.
pub const TAZE_SN: u64 = 600;
/// Talebe bağlanamamış tensiplerden en çok bu kadarı okunur (her biri 1 istek).
pub const BAGSIZ_TENSIP_SINIRI: usize = 2;
/// Saklanan metnin üst sınırı (karakter).
const METIN_SINIRI: usize = 200_000;
/// Saklanan belgenin üst sınırı (bayt).
const BOYUT_SINIRI: usize = 30 * 1024 * 1024;

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// İşin belge isteği (`"belge": {evrak_no?, talep_no?, kalem?, tensip?}`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BelgeIstegi {
    /// Doğrudan bu evrak (UYAP kartından açılan işte bağlı evrak).
    pub evrak_no: Option<i32>,
    /// Talep evrakı (tensibi aranacak).
    pub talep_no: Option<i32>,
    /// Haciz kalemi (`haciz_zincir.kalem`): o kalemdeki en yeni talep.
    pub kalem: Option<String>,
    /// Talebin tensibi istenir.
    pub tensip: bool,
    /// Yalnız evrak listesi UYAP'tan alınır (belge indirilmez; "Belgeler" bölümü).
    pub liste: bool,
    /// Liste alınır ve büroda kaydı olmayan bütün asıl evraklar indirilip kaydedilir ("Büroya ekle" / büro penceresi,
    /// 05.12.2026). Ekler (kendi birim evrak no'su yok) şimdilik indirilmez.
    pub tumu: bool,
    /// `evrak_no`'nun eki (1'den başlayan sıra; UYAP evrak listesindeki `ekEvrakListesi` sırası). Avukatın talebi çoğu
    /// zaman tensip zaptının eki olarak listelenir (05.12.2026, şema 0043).
    pub ek: Option<i16>,
}

/// Gövdeden istek; `belge` yoksa `None`.
pub fn istek_coz(v: &Value) -> Result<Option<BelgeIstegi>, String> {
    if v.is_null() {
        return Ok(None);
    }
    if !v.is_object() {
        return Err("Belge isteği geçersiz.".into());
    }
    let no = |a: &str| -> Result<Option<i32>, String> {
        match v.get(a) {
            None | Some(Value::Null) => Ok(None),
            Some(x) => x.as_i64().and_then(|n| i32::try_from(n).ok()).filter(|n| *n > 0).map(Some).ok_or_else(|| "Evrak numarası geçersiz.".to_string()),
        }
    };
    let kalem = v.get("kalem").and_then(Value::as_str).map(str::trim).filter(|k| !k.is_empty()).map(str::to_string);
    if kalem.as_ref().is_some_and(|k| k.len() > 20 || !k.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')) {
        return Err("Haciz kalemi geçersiz.".into());
    }
    let b = |a: &str| v.get(a).and_then(Value::as_bool).unwrap_or(false);
    let i = BelgeIstegi { evrak_no: no("evrak_no")?, talep_no: no("talep_no")?, kalem, tensip: b("tensip"), liste: b("liste"), tumu: b("tumu"), ek: None };
    let i = BelgeIstegi {
        ek: match v.get("ek") {
            None | Some(Value::Null) => None,
            Some(x) => Some(x.as_i64().and_then(|n| i16::try_from(n).ok()).filter(|n| (1..=500).contains(n)).ok_or("Ek sırası geçersiz.")?),
        },
        ..i
    };
    if i.ek.is_some() && (i.evrak_no.is_none() || i.tensip) {
        return Err("Ek yalnız bir evrakla birlikte istenebilir.".into());
    }
    if i.evrak_no.is_none() && i.talep_no.is_none() && i.kalem.is_none() && !i.liste && !i.tumu {
        return Err("Hangi belgenin isteneceği belli değil.".into());
    }
    Ok(Some(i))
}

/// İsteğin hedefi.
#[derive(Debug, Clone, PartialEq)]
pub enum Hedef {
    /// Bu evrak açılacak (`talep`: tensip / talep isteğinde talebin numarası).
    Evrak { no: i32, talep: Option<i32> },
    /// Kalemde gönderilmiş talep evrak listesinde yok.
    TalepYok,
    /// Talep var, tensibi (henüz) yok.
    TensipYok { talep: i32 },
}

/// İstek → hedef (UYAP'a gitmez; kayıtlı evrak listesi ve haciz zincirinden).
pub fn hedef_bul<C: GenericClient>(c: &mut C, dosya: i64, ist: &BelgeIstegi) -> Result<Hedef, String> {
    if !ist.tensip {
        if let Some(n) = ist.evrak_no.or(ist.talep_no) {
            return Ok(Hedef::Evrak { no: n, talep: ist.talep_no });
        }
    }
    let talep_no = ist.talep_no.or(ist.evrak_no);
    let satir = match (talep_no, &ist.kalem) {
        (Some(t), _) => c
            .query_opt(
                "SELECT talep_evrak_no, tensip_evrak_no FROM haciz_zincir WHERE dosya_id = $1 AND talep_evrak_no = $2
                  ORDER BY tensip_evrak_no IS NULL, kalem LIMIT 1",
                &[&dosya, &t],
            )
            .map_err(hata)?,
        (None, Some(k)) => c
            .query_opt(
                "SELECT talep_evrak_no, tensip_evrak_no FROM haciz_zincir WHERE dosya_id = $1 AND kalem = $2 AND talep_evrak_no IS NOT NULL
                  ORDER BY talep_tarihi DESC NULLS LAST, talep_evrak_no DESC LIMIT 1",
                &[&dosya, k],
            )
            .map_err(hata)?,
        (None, None) => None,
    };
    let Some(s) = satir else {
        // Zincirde olmayan talep (haciz dışı talep ya da liste henüz okunmadı): tensibi bağsız tensiplerden aranır.
        return Ok(match talep_no {
            Some(t) if ist.tensip => Hedef::TensipYok { talep: t },
            _ => Hedef::TalepYok,
        });
    };
    let (talep, tensip): (Option<i32>, Option<i32>) = (s.get(0), s.get(1));
    let Some(talep) = talep else { return Ok(Hedef::TalepYok) };
    Ok(match (ist.tensip, tensip) {
        (false, _) => Hedef::Evrak { no: talep, talep: Some(talep) },
        (true, Some(n)) => Hedef::Evrak { no: n, talep: Some(talep) },
        (true, None) => Hedef::TensipYok { talep },
    })
}

/// Talepten sonra gelmiş, hiçbir talebe bağlanmamış ve içi okunmamış tensipler (yeniden eskiye).
pub fn bagsiz_tensipler<C: GenericClient>(c: &mut C, dosya: i64, talep: i32) -> Result<Vec<i32>, String> {
    let satirlar = c
        .query(
            "SELECT e.birim_evrak_no, e.evrak_turu FROM evrak e
              WHERE e.dosya_id = $1 AND e.birim_evrak_no > $2
                AND e.evrak_tarihi >= COALESCE((SELECT evrak_tarihi FROM evrak WHERE dosya_id = $1 AND birim_evrak_no = $2), '-infinity')
                AND NOT EXISTS (SELECT 1 FROM haciz_zincir z WHERE z.dosya_id = e.dosya_id AND z.tensip_evrak_no = e.birim_evrak_no)
                AND NOT EXISTS (SELECT 1 FROM haciz_belge b WHERE b.dosya_id = e.dosya_id AND b.birim_evrak_no = e.birim_evrak_no AND b.tur = 'tensip')
              ORDER BY e.evrak_tarihi DESC NULLS LAST, e.birim_evrak_no DESC",
            &[&dosya, &talep],
        )
        .map_err(hata)?;
    Ok(satirlar.iter().filter(|s| hk::belge_turu(&s.get::<_, String>(1)) == Some("tensip")).map(|s| s.get(0)).take(BAGSIZ_TENSIP_SINIRI).collect())
}

/// Belgenin biçimi.
pub fn bicim(bayt: &[u8]) -> &'static str {
    let bas = &bayt[..bayt.len().min(1024)];
    if bas.windows(4).any(|w| w == b"%PDF") {
        "pdf"
    // Taranmış belgeler (05.12.2026): eskiden "diger" sayılıp gösterilemiyordu.
    } else if bayt.starts_with(b"II*\x00") || bayt.starts_with(b"MM\x00*") {
        "tiff"
    } else if bayt.starts_with(b"\xff\xd8\xff") {
        "jpeg"
    } else if bayt.starts_with(b"\x89PNG\r\n\x1a\n") {
        "png"
    } else if crate::udf_pdf::udf_zip_mi(bayt) {
        "udf"
    } else if bayt.starts_with(b"PK") {
        "paket"
    } else if crate::udf_oku::oku_her_bicim(bayt).is_some() {
        "udf"
    } else {
        "diger"
    }
}

/// Belgenin okunabilen metni (bozuk belgede çökmez; boş döner).
pub fn metin_cikar(bayt: &[u8]) -> String {
    let m = std::panic::catch_unwind(|| match bicim(bayt) {
        "pdf" => {
            let i = bayt.windows(4).position(|w| w == b"%PDF").unwrap_or(0);
            crate::pdf_metin::metin_ya_da_kaba(&bayt[i..])
        }
        "udf" => crate::udf_oku::oku_her_bicim(bayt).map(|u| u.metin).unwrap_or_default(),
        "paket" => crate::pdf_metin::belge_metni(bayt),
        _ => String::new(),
    })
    .unwrap_or_default();
    m.chars().take(METIN_SINIRI).collect()
}

/// Belgeyi kaydeder (varsa yenisiyle değiştirir).
pub fn kaydet<C: GenericClient>(c: &mut C, dosya: i64, no: i32, bayt: &[u8]) -> Result<(), String> {
    kaydet_ek(c, dosya, no, 0, bayt)
}

/// Belgeyi ya da ekini (`ek` > 0: evrak listesindeki sırası) kaydeder. Ekin türü olarak ekin adı yazılır.
pub fn kaydet_ek<C: GenericClient>(c: &mut C, dosya: i64, no: i32, ek: i16, bayt: &[u8]) -> Result<(), String> {
    if bayt.len() > BOYUT_SINIRI {
        return Err(format!("evrak {no}: belge çok büyük ({} MB), saklanmadı", bayt.len() / (1024 * 1024)));
    }
    let tur: String = c
        .query_opt(
            "SELECT CASE WHEN $3::smallint = 0 THEN evrak_turu
                         ELSE COALESCE(CASE WHEN jsonb_typeof(ekler) = 'array' THEN ekler -> ($3::int - 1) ->> 'ad' END, '') END
               FROM evrak WHERE dosya_id = $1 AND birim_evrak_no = $2",
            &[&dosya, &no, &ek],
        )
        .map_err(hata)?
        .map(|s| s.get::<_, String>(0).chars().take(64).collect())
        .unwrap_or_default();
    let (b, metin) = (bicim(bayt), metin_cikar(bayt));
    let alan = crate::kimlik::ofis_hesabi().unwrap_or_default().chars().take(120).collect::<String>();
    // İçerik SHA-256 özetiyle bir kez saklanır (şema 0044): aynı belge başka evrak numarasıyla geldiyse yeniden yazılmaz.
    use sha2::Digest;
    let ozet: Vec<u8> = sha2::Sha256::digest(bayt).to_vec();
    let boyut = bayt.len() as i32;
    c.execute("INSERT INTO belge_icerik (ozet, veri, boyut) VALUES ($1, $2, $3) ON CONFLICT (ozet) DO NOTHING", &[&ozet, &bayt, &boyut])
        .map_err(hata)?;
    c.execute(
        "INSERT INTO evrak_belge (dosya_id, birim_evrak_no, ek_sira, tur, bicim, ozet, metin, alan) VALUES ($1, $2, $8, $3, $4, $5, $6, $7)
         ON CONFLICT (dosya_id, birim_evrak_no, ek_sira) DO UPDATE SET tur = EXCLUDED.tur, bicim = EXCLUDED.bicim, ozet = EXCLUDED.ozet,
             metin = EXCLUDED.metin, alan = EXCLUDED.alan, alim = now()",
        &[&dosya, &no, &tur, &b, &ozet, &metin, &alan, &ek],
    )
    .map_err(hata)?;
    Ok(())
}

/// Kayıtlı belgenin aslı (UYAP'tan geldiği gibi); kayıtlı değilse `None`.
pub fn veri_oku<C: GenericClient>(c: &mut C, dosya: i64, no: i32) -> Result<Option<Vec<u8>>, String> {
    veri_oku_ek(c, dosya, no, 0)
}

/// Kayıtlı belgenin ya da ekinin aslı; kayıtlı değilse `None`.
pub fn veri_oku_ek<C: GenericClient>(c: &mut C, dosya: i64, no: i32, ek: i16) -> Result<Option<Vec<u8>>, String> {
    Ok(c.query_opt("SELECT b.veri FROM evrak_belge e JOIN belge_icerik b ON b.ozet = e.ozet
                     WHERE e.dosya_id = $1 AND e.birim_evrak_no = $2 AND e.ek_sira = $3", &[&dosya, &no, &ek])
        .map_err(hata)?
        .map(|s| s.get(0)))
}

pub fn var_mi<C: GenericClient>(c: &mut C, dosya: i64, no: i32) -> Result<bool, String> {
    var_mi_ek(c, dosya, no, 0)
}

pub fn var_mi_ek<C: GenericClient>(c: &mut C, dosya: i64, no: i32, ek: i16) -> Result<bool, String> {
    Ok(c.query_opt("SELECT 1 FROM evrak_belge WHERE dosya_id = $1 AND birim_evrak_no = $2 AND ek_sira = $3", &[&dosya, &no, &ek])
        .map_err(hata)?
        .is_some())
}

/// Kayıtlı belgenin bilgisi ve metni (`/__cu__/veri/evrak_belge?dosya=&no=`). Belgenin kendisi dönmez ([`pdf`]).
pub fn oku<C: GenericClient>(c: &mut C, dosya: i64, no: i32) -> Result<Value, String> {
    oku_ek(c, dosya, no, 0)
}

/// [`oku`], ek için de (`ek` > 0): ekin türü yerine adı, haciz okuyucusunun içeriği yalnız asıl evrakta.
pub fn oku_ek<C: GenericClient>(c: &mut C, dosya: i64, no: i32, ek: i16) -> Result<Value, String> {
    let evrak = c
        .query_opt(
            "SELECT evrak_turu, aciklama, to_char(evrak_tarihi, 'DD.MM.YYYY HH24:MI') FROM evrak WHERE dosya_id = $1 AND birim_evrak_no = $2",
            &[&dosya, &no],
        )
        .map_err(hata)?
        .map(|s| json!({"tur": s.get::<_, String>(0), "aciklama": s.get::<_, String>(1), "tarih": s.get::<_, Option<String>>(2)}));
    // Haciz okuyucusunun çözdüğü içerik (tensipte karar ve gerekçeler); ekte yok.
    let okunan: Option<Value> = if ek > 0 { None } else { c
        .query_opt("SELECT tur, icerik FROM haciz_belge WHERE dosya_id = $1 AND birim_evrak_no = $2 AND tur NOT IN ('okunamadi', 'alinamadi')", &[&dosya, &no])
        .map_err(hata)?
        .map(|s| {
            let mut v: Value = s.get(1);
            if let Some(o) = v.as_object_mut() {
                o.insert("tur".into(), json!(s.get::<_, String>(0)));
            }
            v
        }) };
    let s = c
        .query_opt(
            "SELECT tur, bicim, metin, to_char(alim, 'DD.MM.YYYY HH24:MI'), (SELECT b.boyut FROM belge_icerik b WHERE b.ozet = evrak_belge.ozet), alan FROM evrak_belge
              WHERE dosya_id = $1 AND birim_evrak_no = $2 AND ek_sira = $3",
            &[&dosya, &no, &ek],
        )
        .map_err(hata)?;
    Ok(match s {
        None => json!({"var": false, "no": no, "ek": ek, "evrak": evrak, "okunan": okunan}),
        Some(s) => json!({
            "var": true, "no": no, "ek": ek, "tur": s.get::<_, String>(0), "bicim": s.get::<_, String>(1), "metin": s.get::<_, String>(2),
            "alim": s.get::<_, Option<String>>(3), "boyut": s.get::<_, i32>(4), "alan": s.get::<_, String>(5), "evrak": evrak, "okunan": okunan,
        }),
    })
}

/// Düz XML UDF'yi zip paketine sarar (PDF üretici zip bekler).
fn udf_paketle(xml: &[u8]) -> Result<Vec<u8>, String> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    z.start_file("content.xml", zip::write::SimpleFileOptions::default()).map_err(|e| e.to_string())?;
    z.write_all(xml).map_err(|e| e.to_string())?;
    Ok(z.finish().map_err(|e| e.to_string())?.into_inner())
}

/// Paketteki ilk PDF (e-Yazışma paketi `.eyp`: üst yazı).
fn paketteki_pdf(bayt: &[u8]) -> Option<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bayt)).ok()?;
    for i in 0..zip.len().min(50) {
        let Ok(mut f) = zip.by_index(i) else { continue };
        if !f.name().to_lowercase().ends_with(".pdf") || f.size() > 40 * 1024 * 1024 {
            continue;
        }
        let mut ic = Vec::new();
        if (&mut f).take(40 * 1024 * 1024).read_to_end(&mut ic).is_ok() && !ic.is_empty() {
            return Some(ic);
        }
    }
    None
}

/// Belgenin PDF hâli.
pub fn pdf_yap(bayt: &[u8]) -> Result<Vec<u8>, String> {
    match bicim(bayt) {
        "pdf" => {
            let i = bayt.windows(4).position(|w| w == b"%PDF").unwrap_or(0);
            Ok(bayt[i..].to_vec())
        }
        "udf" if bayt.starts_with(b"PK") => crate::udf_pdf::udf_pdf_uret(bayt),
        "udf" => crate::udf_pdf::udf_pdf_uret(&udf_paketle(bayt)?),
        "paket" => paketteki_pdf(bayt).ok_or_else(|| "paketin içinde gösterilebilecek PDF yok".to_string()),
        b @ ("tiff" | "jpeg" | "png") => crate::evrak_toplu::_pdfe_cevir_rust(bayt, b, ""),
        _ => Err("bu biçimdeki belge gösterilemiyor".into()),
    }
}

/// Kayıtlı belgenin PDF baytları. Dış hata: belge yok / veritabanı; iç hata: belge PDF'e çevrilemedi (neden).
pub fn pdf_bayt<C: GenericClient>(c: &mut C, dosya: i64, no: i32, ek: i16) -> Result<Result<Vec<u8>, String>, String> {
    let Some(bayt) = veri_oku_ek(c, dosya, no, ek)? else {
        return Err(if ek > 0 { format!("Evrak {no} eki {ek} büro veritabanında yok.") } else { format!("Evrak {no} büro veritabanında yok.") });
    };
    Ok(std::panic::catch_unwind(|| pdf_yap(&bayt)).unwrap_or_else(|_| Err("belge çevrilemedi".into())))
}

/// Kayıtlı belgenin PDF'i, base64 (`/__cu__/veri/evrak_belge_pdf?dosya=&no=`). Gösterilemiyorsa `pdf: null` + neden.
/// Eski uç (geriye uyum). Arayüz artık ikili `evrak_pdf` ucunu kullanır: base64 belgeyi ~%33 büyütüp bellekte birkaç
/// kopya tutuyordu ve tarayıcı önbelleğe alamıyordu.
pub fn pdf<C: GenericClient>(c: &mut C, dosya: i64, no: i32) -> Result<Value, String> {
    Ok(match pdf_bayt(c, dosya, no, 0)? {
        Ok(p) => json!({"pdf": base64::engine::general_purpose::STANDARD.encode(p)}),
        Err(e) => json!({"pdf": null, "neden": e}),
    })
}

/// İşin belgesi, yalnız kayıtlı veriden (`/__cu__/veri/is_belgesi?dosya=&evrak=&talep=&kalem=&tensip=`): hedef ve
/// kayıtlıysa belge bilgisi. Arayüz belge kayıtlıysa UYAP'a hiç gitmez.
pub fn cozumle<C: GenericClient>(c: &mut C, dosya: i64, ist: &BelgeIstegi) -> Result<Value, String> {
    Ok(match hedef_bul(c, dosya, ist)? {
        Hedef::Evrak { no, talep } => json!({"hedef": "evrak", "no": no, "talep": talep, "belge": oku_ek(c, dosya, no, ist.ek.unwrap_or(0))?}),
        Hedef::TalepYok => json!({"hedef": "talep_yok"}),
        Hedef::TensipYok { talep } => json!({"hedef": "tensip_yok", "talep": talep}),
    })
}

type Harita = HashMap<i32, (String, Vec<(String, String)>)>;

/// Dosyanın taze UYAP bilgisi: kimlik, evrak numarası → evrak kimliği, görüntüleme hazırlığı yapıldı mı.
struct Taze {
    zaman: Instant,
    uyap_id: String,
    harita: Harita,
    hazir: bool,
}

fn taze_depo() -> &'static Mutex<HashMap<i64, Taze>> {
    static D: OnceLock<Mutex<HashMap<i64, Taze>>> = OnceLock::new();
    D.get_or_init(|| Mutex::new(HashMap::new()))
}

fn taze_al(dosya: i64) -> Option<(String, Harita, bool)> {
    let mut d = taze_depo().lock().unwrap();
    d.retain(|_, t| t.zaman.elapsed().as_secs() < TAZE_SN);
    d.get(&dosya).map(|t| (t.uyap_id.clone(), t.harita.clone(), t.hazir))
}

/// Hafızadaki UYAP dosya kimliği (süresi geçmemişse): tek dosya işi dosyayı yeniden aramaz.
pub(crate) fn taze_kimlik(dosya: i64) -> Option<String> {
    taze_al(dosya).map(|(k, _, _)| k)
}

fn taze_yaz(dosya: i64, uyap_id: &str, harita: Option<Harita>, hazir: bool) {
    let mut d = taze_depo().lock().unwrap();
    match (d.get_mut(&dosya), harita) {
        (Some(t), None) if t.uyap_id == uyap_id => t.hazir |= hazir,
        (_, Some(h)) => {
            d.insert(dosya, Taze { zaman: Instant::now(), uyap_id: uyap_id.to_string(), harita: h, hazir });
        }
        _ => {}
    }
}

pub(crate) fn taze_sil(dosya: i64) {
    taze_depo().lock().unwrap().remove(&dosya);
}

/// Dosyanın kayıtlı evrak listesi ("Belgeler" bölümü; `/__cu__/veri/evrak_listesi?dosya=`). UYAP'a gitmez.
pub fn dosya_evraklari<C: GenericClient>(c: &mut C, dosya: i64) -> Result<Value, String> {
    // yas_dk: liste kaç dakika önce UYAP'tan alındı (alınmadıysa null). Arayüz eskiyse listeyi kendiliğinden tazeler.
    let (alim, yas_dk, dosya_no, yargi): (Option<String>, Option<i64>, String, Option<i16>) = c
        .query_opt(
            "SELECT to_char(evrak_listesi_zamani, 'DD.MM.YYYY HH24:MI'),
                    (EXTRACT(EPOCH FROM (now() - evrak_listesi_zamani)) / 60)::bigint, dosya_no, yargi_turu
               FROM dosya WHERE id = $1",
            &[&dosya],
        )
        .map_err(hata)?
        .map(|s| (s.get(0), s.get(1), s.get(2), s.get(3)))
        .unwrap_or((None, None, String::new(), None));
    let satirlar = c
        .query(
            "SELECT e.birim_evrak_no, e.evrak_turu, e.aciklama, to_char(e.evrak_tarihi, 'DD.MM.YYYY HH24:MI'), to_char(e.evrak_tarihi, 'YYYY-MM-DD HH24:MI'),
                    e.gonderen, COALESCE(jsonb_array_length(CASE WHEN jsonb_typeof(e.ekler) = 'array' THEN e.ekler END), 0),
                    (b.birim_evrak_no IS NOT NULL),
                    COALESCE((SELECT jsonb_agg(x ->> 'ad' ORDER BY i) FROM jsonb_array_elements(CASE WHEN jsonb_typeof(e.ekler) = 'array' THEN e.ekler END)
                                                                        WITH ORDINALITY AS a(x, i)), '[]'::jsonb),
                    COALESCE((SELECT array_agg(k.ek_sira) FROM evrak_belge k WHERE k.dosya_id = e.dosya_id AND k.birim_evrak_no = e.birim_evrak_no AND k.ek_sira > 0),
                             '{}'::smallint[]),
                    e.evrak_tip, e.dosya_grubu
               FROM evrak e LEFT JOIN evrak_belge b ON b.dosya_id = e.dosya_id AND b.birim_evrak_no = e.birim_evrak_no AND b.ek_sira = 0
              WHERE e.dosya_id = $1 ORDER BY e.evrak_tarihi DESC NULLS LAST, e.birim_evrak_no DESC",
            &[&dosya],
        )
        .map_err(hata)?;
    let evraklar: Vec<Value> = satirlar
        .iter()
        .map(|s| {
            // Ekler: listedeki sırası (1'den), adı ve büroda kayıtlı mı (05.12.2026: ekler "Belgeler"de satır olarak görünür).
            let kayitli_ekler: Vec<i16> = s.get(9);
            let adlar: Value = s.get(8);
            let ekler: Vec<Value> = adlar
                .as_array()
                .map(|a| {
                    a.iter()
                        .enumerate()
                        .map(|(i, ad)| {
                            let sira = i as i16 + 1;
                            json!({"sira": sira, "ad": ad.as_str().unwrap_or(""), "kayitli": kayitli_ekler.contains(&sira)})
                        })
                        .collect()
                })
                .unwrap_or_default();
            json!({
                "no": s.get::<_, i32>(0), "tur": s.get::<_, String>(1), "aciklama": s.get::<_, String>(2), "tarih": s.get::<_, Option<String>>(3),
                "sira": s.get::<_, Option<String>>(4), "gonderen": s.get::<_, String>(5), "ek": s.get::<_, i32>(6), "kayitli": s.get::<_, bool>(7),
                "ekler": ekler,
                // GLN gelen / GDN giden / DOSYA (dava penceresi dilekçeleri gelen-giden ayırır; 15.12.2026).
                "tip": s.get::<_, String>(10),
                "grup": s.get::<_, String>(11),
            })
        })
        .collect();
    // Yalnız dava dosyası: icra penceresi (talimat dosyasının grupları dahil) eskisi gibi tek liste gösterir.
    let dava = yargi.is_some_and(|y| y != crate::icra_veri::YargiTuru::Icra.kod());
    let kendi = kendi_grubu(&dosya_no, evraklar.iter().map(|e| e["grup"].as_str().unwrap_or("")));
    let evraklar: Vec<Value> = evraklar
        .into_iter()
        .map(|mut e| {
            // Başka dosyanın evrakı (görevsizlikle gelen önceki dosya, tevzi): grup adı; dosyanın kendisininki boş.
            let g = e["grup"].as_str().unwrap_or("").trim().to_string();
            e["diger_dosya"] = if !dava || g.is_empty() || Some(g.as_str()) == kendi.as_deref() { Value::Null } else { Value::String(grup_etiketi(&g)) };
            e
        })
        .collect();
    Ok(json!({"alim": alim, "yas_dk": yas_dk, "evraklar": evraklar}))
}

/// UYAP evrak listesindeki gruplardan dosyanın kendisininki ("<no>(<tür>)"): numarası dosya numarasıyla aynı olan,
/// tevzi grubu olmayan; bulunamazsa en çok evrakı olan grup. Grup yoksa `None`.
fn kendi_grubu<'a>(dosya_no: &str, gruplar: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut sayim: Vec<(String, usize)> = Vec::new();
    for g in gruplar.map(str::trim).filter(|g| !g.is_empty()) {
        match sayim.iter_mut().find(|(a, _)| a == g) {
            Some((_, n)) => *n += 1,
            None => sayim.push((g.to_string(), 1)),
        }
    }
    let no = |g: &str| g.split('(').next().unwrap_or("").trim().to_string();
    let tevzi = |g: &str| crate::icra_tebligat::tr_kucuk(g).contains("tevzi");
    sayim
        .iter()
        .find(|(g, _)| !tevzi(g) && no(g) == dosya_no.trim())
        .or_else(|| sayim.iter().filter(|(g, _)| !tevzi(g)).max_by_key(|(_, n)| *n))
        .map(|(g, _)| g.clone())
}

/// "2022/123(Hukuk Dava Dosyası)" → "2022/123 (Hukuk Dava Dosyası)".
fn grup_etiketi(g: &str) -> String {
    match g.split_once('(') {
        Some((no, tur)) => format!("{} ({}", no.trim(), tur.trim()),
        None => g.to_string(),
    }
}

/// Belgeyi UYAP'tan indirir. Dış hata: ağ / iptal; iç hata: UYAP vermedi.
async fn indir<U: Uyap>(u: &U, uyap_id: &str, evrak_id: String, hazir: &mut bool) -> Result<Result<Vec<u8>, String>, String> {
    if !*hazir {
        // Belge görüntüleyicinin hazırlık isteği: dosya başına bir kez.
        u.post(evrak_toplu::DOC_VIEWER_HAZIRLIK, json!({"dosyaId": uyap_id})).await?;
        *hazir = true;
    }
    let params = std::collections::HashMap::from([("evrakId".to_string(), evrak_id), ("dosyaId".to_string(), uyap_id.to_string())]);
    let (st, bayt) = u.indir(evrak_toplu::EVRAK_ICERIK, params).await?;
    Ok(if st < 400 && crate::icra_haciz_indir::belge_mi(&bayt) {
        Ok(bayt)
    } else if st >= 400 {
        Err(format!("UYAP belgeyi vermedi (HTTP {st})"))
    } else {
        Err("UYAP belge yerine başka içerik verdi".into())
    })
}

/// İndirilen belgeyi kaydeder; haciz okuyucusu olan türde (talep, tensip …) içeriği de çözer.
fn indirileni_kaydet<C: GenericClient>(c: &mut C, dosya: i64, no: i32, bayt: &[u8]) -> Result<(), String> {
    kaydet(c, dosya, no, bayt)?;
    let tur: Option<String> = c.query_opt("SELECT evrak_turu FROM evrak WHERE dosya_id = $1 AND birim_evrak_no = $2", &[&dosya, &no]).map_err(hata)?.map(|s| s.get(0));
    if let Some(tur) = tur {
        hk::belge_oku_kaydet(c, dosya, no, &tur, bayt)?;
    }
    Ok(())
}

/// Dosyanın bütün belgeleri: evrak listesi alınır, büroda kaydı olmayan her asıl evrak (en yeniden eskiye) indirilip
/// aslıyla kaydedilir. Kayıtlı olana istek atılmaz; istek aralığı `_uyap`'ın kuralı. Bir belge alınamazsa sonrakine geçilir.
async fn tumunu_indir<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &str, etiket: &str) -> Result<(), String> {
    let bugun = chrono::Local::now().date_naive();
    t.mesaj_yaz(format!("{etiket}: evrak listesi alınıyor…"));
    let evraklar = match crate::icra_guncelle::evrak_listesi(u, uyap_id).await? {
        Ok(l) => l,
        Err(neden) => {
            let m = format!("{etiket}: evrak listesi alınamadı ({neden}).");
            t.uyari(m.clone());
            sonuc_yaz(t, json!({"durum": "hata", "mesaj": m}));
            return Ok(());
        }
    };
    let liste = evraklar.clone();
    let kayitli: std::collections::HashSet<(i32, i16)> = vt(move |c| {
        kayit::evrak_listesi_kaydet(c, dosya, &liste)?;
        hk::zincirleri_guncelle(c, Some(dosya), bugun)?;
        Ok(c.query("SELECT birim_evrak_no, ek_sira FROM evrak_belge WHERE dosya_id = $1", &[&dosya])
            .map_err(hata)?
            .iter()
            .map(|s| (s.get::<_, i32>(0), s.get::<_, i16>(1)))
            .collect())
    })
    .await?;
    let harita = crate::icra_haciz_indir::kimlik_haritasi(&evraklar);
    taze_yaz(dosya, uyap_id, Some(harita.clone()), false);
    // İndirilecekler: (evrak no, ek sırası, UYAP kimliği); asıl evrak (ek 0) ve ekleri (listedeki sırası), en yeniden eskiye.
    let mut isler: Vec<(i32, i16, String)> = Vec::new();
    let mut onceden = 0usize;
    for (no, (k, ekler)) in &harita {
        let parcalar = std::iter::once((0i16, k)).chain(ekler.iter().enumerate().map(|(i, (_, ek))| (i as i16 + 1, ek)));
        for (ek, kimlik) in parcalar {
            if kimlik.is_empty() {
                continue;
            }
            if kayitli.contains(&(*no, ek)) {
                onceden += 1;
            } else {
                isler.push((*no, ek, kimlik.clone()));
            }
        }
    }
    isler.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let toplam = isler.len();
    let ek_sayisi: usize = harita.values().map(|(_, e)| e.len()).sum();
    t.inner.lock().unwrap().rapor.push(format!("✔ Evrak listesi alındı ({} evrak, {ek_sayisi} ek; {onceden} belge zaten büroda).", harita.len()));
    let (mut alinan, mut hatali, mut hazir) = (0usize, 0usize, false);
    for (i, (no, ek, k)) in isler.into_iter().enumerate() {
        t.mesaj_yaz(format!("{etiket}: belgeler indiriliyor ({}/{toplam})…", i + 1));
        match indir(u, uyap_id, k, &mut hazir).await? {
            Ok(bayt) => {
                vt(move |c| if ek == 0 { indirileni_kaydet(c, dosya, no, &bayt) } else { kaydet_ek(c, dosya, no, ek, &bayt) }).await?;
                alinan += 1;
            }
            Err(e) => {
                hatali += 1;
                if hatali <= 5 {
                    let ad = if ek > 0 { format!("evrak {no} eki {ek}") } else { format!("evrak {no}") };
                    t.uyari(format!("{etiket} {ad}: alınamadı ({e})"));
                }
            }
        }
    }
    taze_yaz(dosya, uyap_id, None, hazir);
    if alinan > 0 {
        vt(move |c| hk::zincirleri_guncelle(c, Some(dosya), bugun).map(|_| ())).await?;
    }
    let mut m = format!("{etiket}: {alinan} belge indirildi ve büroya kaydedildi");
    if onceden > 0 {
        m.push_str(&format!(", {onceden} belge zaten kayıtlıydı"));
    }
    if hatali > 0 {
        m.push_str(&format!(", {hatali} belge alınamadı"));
    }
    m.push('.');
    t.inner.lock().unwrap().rapor.push(format!("✔ {m}"));
    sonuc_yaz(t, json!({"durum": "liste", "sayi": harita.len(), "alinan": alinan, "hatali": hatali, "mesaj": m}));
    Ok(())
}

/// İşin sonucu (`belge_sonuc`): `{durum: var | talep_yok | tensip_yok | hata, no?, talep?, mesaj}`.
fn sonuc_yaz(t: &Tarama, v: Value) {
    let mut g = t.inner.lock().unwrap();
    g.belge_sonuc = v;
}

/// Tek dosya işinin belge adımı (dosya UYAP'ta bulunmuş, `uyap_id` taze).
pub(crate) async fn adim<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, etiket: &str, ist: &BelgeIstegi) -> Result<(), String> {
    t.asama("belge", 1);
    if ist.tumu {
        return tumunu_indir(t, u, dosya, uyap_id, etiket).await;
    }
    let bugun = chrono::Local::now().date_naive();
    // Hafızadaki taze liste: tensip kontrolü ve "listeyi al" dışında, hedef evrak içindeyse liste yeniden okunmaz.
    let onbellek = taze_al(dosya).filter(|(k, _, _)| k == uyap_id);
    let mut hedef = None;
    if let (Some((_, h, _)), false, false) = (&onbellek, ist.tensip, ist.liste) {
        let i2 = ist.clone();
        let hd = vt(move |c| hedef_bul(c, dosya, &i2)).await?;
        if matches!(hd, Hedef::Evrak { no, .. } if h.contains_key(&no)) {
            hedef = Some(hd);
        }
    }
    let (harita, mut hazir, hafizadan) = match (hedef.is_some(), onbellek) {
        (true, Some((_, h, hz))) => (h, hz, true),
        _ => {
            t.mesaj_yaz(format!("{etiket}: evrak listesi alınıyor…"));
            let evraklar = match crate::icra_guncelle::evrak_listesi(u, uyap_id).await? {
                Ok(l) => l,
                Err(neden) => {
                    let m = format!("{etiket}: evrak listesi alınamadı ({neden}).");
                    t.uyari(m.clone());
                    sonuc_yaz(t, json!({"durum": "hata", "mesaj": m}));
                    return Ok(());
                }
            };
            // Ek satırları ("12-ek1") sayılmaz: yalnız asıl evraklar.
            let sayi = evraklar.iter().filter(|e| kayit::birim_evrak_no(e).is_some()).count();
            let (liste, i2) = (evraklar.clone(), ist.clone());
            let hd = vt(move |c| {
                kayit::evrak_listesi_kaydet(c, dosya, &liste)?;
                hk::zincirleri_guncelle(c, Some(dosya), bugun)?;
                if i2.liste && i2.evrak_no.is_none() && i2.talep_no.is_none() && i2.kalem.is_none() {
                    return Ok(None);
                }
                hedef_bul(c, dosya, &i2).map(Some)
            })
            .await?;
            t.inner.lock().unwrap().rapor.push(format!("✔ Evrak listesi alındı ({sayi} evrak)."));
            let h = crate::icra_haciz_indir::kimlik_haritasi(&evraklar);
            taze_yaz(dosya, uyap_id, Some(h.clone()), false);
            let Some(hd) = hd else {
                let m = format!("{etiket}: evrak listesi UYAP'tan alındı ({sayi} evrak).");
                sonuc_yaz(t, json!({"durum": "liste", "sayi": sayi, "mesaj": m}));
                return Ok(());
            };
            hedef = Some(hd);
            (h, false, false)
        }
    };
    let mut hedef = hedef.expect("hedef");
    let kimlik = |no: i32| harita.get(&no).map(|(k, _)| k.clone()).filter(|k| !k.is_empty());
    // Ekinde kalem yazmayan tensip talebe ancak içi okununca bağlanır.
    if let Hedef::TensipYok { talep } = hedef {
        let adaylar = vt(move |c| bagsiz_tensipler(c, dosya, talep)).await?;
        let mut okunan = 0;
        for no in adaylar {
            let Some(k) = kimlik(no) else { continue };
            t.mesaj_yaz(format!("{etiket}: tensip zaptı okunuyor (evrak {no})…"));
            match indir(u, uyap_id, k, &mut hazir).await? {
                Ok(bayt) => {
                    taze_yaz(dosya, uyap_id, None, hazir);
                    vt(move |c| indirileni_kaydet(c, dosya, no, &bayt)).await?;
                    okunan += 1;
                }
                Err(e) => t.uyari(format!("{etiket} evrak {no}: tensip alınamadı ({e})")),
            }
        }
        if okunan > 0 {
            let i2 = ist.clone();
            hedef = vt(move |c| {
                hk::zincirleri_guncelle(c, Some(dosya), bugun)?;
                hedef_bul(c, dosya, &i2)
            })
            .await?;
        }
    }
    let v = match hedef {
        Hedef::TalepYok => json!({"durum": "talep_yok", "mesaj": format!("{etiket}: bu kalemde gönderilmiş haciz talebi UYAP'ın evrak listesinde bulunamadı.")}),
        Hedef::TensipYok { talep } => json!({"durum": "tensip_yok", "talep": talep,
            "mesaj": format!("{etiket}: talebin (evrak {talep}) tensip zaptı henüz gelmemiş. Evrak listesi güncellendi.")}),
        Hedef::Evrak { no, .. } if ist.ek.is_some() => {
            // Evrakın eki: kimliği taze listedeki ek sırasından; kayıtlıysa istek atılmaz.
            let ek = ist.ek.unwrap_or(0);
            let kayitli = vt(move |c| var_mi_ek(c, dosya, no, ek)).await?;
            let ek_kimlik = harita.get(&no).and_then(|(_, e)| e.get(usize::try_from(ek - 1).ok()?)).map(|(_, k)| k.clone()).filter(|k| !k.is_empty());
            if kayitli {
                json!({"durum": "var", "no": no, "ek": ek, "mesaj": format!("{etiket}: evrak {no} eki {ek} zaten büro veritabanında.")})
            } else if let Some(k) = ek_kimlik {
                t.mesaj_yaz(format!("{etiket}: evrak {no} eki {ek} UYAP'tan alınıyor…"));
                match indir(u, uyap_id, k, &mut hazir).await? {
                    Ok(bayt) => {
                        taze_yaz(dosya, uyap_id, None, hazir);
                        vt(move |c| kaydet_ek(c, dosya, no, ek, &bayt)).await?;
                        json!({"durum": "var", "no": no, "ek": ek, "mesaj": format!("{etiket}: evrak {no} eki {ek} UYAP'tan alındı.")})
                    }
                    Err(e) => {
                        taze_sil(dosya);
                        json!({"durum": "hata", "no": no, "ek": ek, "mesaj": format!("{etiket}: evrak {no} eki {ek} alınamadı ({e}).")})
                    }
                }
            } else {
                taze_sil(dosya);
                json!({"durum": "hata", "no": no, "ek": ek, "mesaj": format!("{etiket}: evrak {no} eki {ek} UYAP'ın evrak listesinde yok. Yeniden deneyin.")})
            }
        }
        Hedef::Evrak { no, talep } => {
            let kayitli = vt(move |c| var_mi(c, dosya, no)).await?;
            let ad = if ist.tensip { "Tensip zaptı" } else { "Belge" };
            if kayitli {
                json!({"durum": "var", "no": no, "talep": talep, "mesaj": format!("{etiket}: {ad} (evrak {no}) zaten büro veritabanında.")})
            } else {
                match kimlik(no) {
                    None => json!({"durum": "hata", "no": no, "talep": talep, "mesaj": format!("{etiket}: evrak {no} UYAP'ın evrak listesinde yok (silinmiş olabilir).")}),
                    Some(k) => {
                        t.mesaj_yaz(format!("{etiket}: evrak {no} UYAP'tan alınıyor…"));
                        match indir(u, uyap_id, k, &mut hazir).await? {
                            Ok(bayt) => {
                                taze_yaz(dosya, uyap_id, None, hazir);
                                vt(move |c| {
                                    indirileni_kaydet(c, dosya, no, &bayt)?;
                                    hk::zincirleri_guncelle(c, Some(dosya), bugun).map(|_| ())
                                })
                                .await?;
                                json!({"durum": "var", "no": no, "talep": talep, "mesaj": format!("{etiket}: {ad} (evrak {no}) UYAP'tan alındı.")})
                            }
                            Err(e) => {
                                // Hafızadaki kimlikler eskimiş olabilir (UYAP oturumu değişti): bir sonraki deneme taze başlar.
                                taze_sil(dosya);
                                let ek = if hafizadan { " Yeniden deneyin." } else { "" };
                                json!({"durum": "hata", "no": no, "talep": talep, "mesaj": format!("{etiket}: evrak {no} alınamadı ({e}).{ek}")})
                            }
                        }
                    }
                }
            }
        }
    };
    if let Some(m) = v["mesaj"].as_str() {
        t.inner.lock().unwrap().rapor.push(m.to_string());
    }
    sonuc_yaz(t, v);
    Ok(())
}

/// Bitiş mesajı.
pub(crate) fn bitis_mesaji(v: &Value) -> String {
    v["mesaj"].as_str().unwrap_or("Belge işi bitti.").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn istek_cozumu() {
        assert_eq!(istek_coz(&Value::Null).unwrap(), None);
        let i = istek_coz(&json!({"evrak_no": 12})).unwrap().unwrap();
        assert_eq!(i, BelgeIstegi { evrak_no: Some(12), ..Default::default() });
        // "Bütün belgeler" tek başına geçerli bir istek
        assert_eq!(istek_coz(&json!({"tumu": true})).unwrap(), Some(BelgeIstegi { tumu: true, ..Default::default() }));
        let i = istek_coz(&json!({"kalem": "banka", "tensip": true})).unwrap().unwrap();
        assert_eq!((i.kalem.as_deref(), i.tensip), (Some("banka"), true));
        assert!(istek_coz(&json!({})).is_err(), "hedefsiz");
        assert!(istek_coz(&json!({"liste": true})).unwrap().unwrap().liste);
        assert!(istek_coz(&json!({"evrak_no": -1})).is_err());
        assert!(istek_coz(&json!({"kalem": "x; DROP"})).is_err());
        assert!(istek_coz(&json!(5)).is_err());
    }

    #[test]
    fn bicim_ve_pdf() {
        let udf = crate::udf_oku::deneme_udf("<template format_id=\"1.7\"><content><![CDATA[Merhaba tensip]]></content></template>");
        assert_eq!(bicim(&udf), "udf");
        assert!(metin_cikar(&udf).contains("Merhaba tensip"));
        assert!(pdf_yap(&udf).unwrap().starts_with(b"%PDF"));
        // Düz XML UDF de PDF'e çevrilir.
        let xml = b"<template format_id=\"1.7\"><content><![CDATA[Duz xml]]></content></template>";
        assert_eq!(bicim(xml), "udf");
        assert!(pdf_yap(xml).unwrap().starts_with(b"%PDF"));
        let p = crate::pdf_metin::deneme_pdf(&["Tensip zapti"]);
        assert_eq!(bicim(&p), "pdf");
        assert_eq!(pdf_yap(&p).unwrap(), p);
        assert_eq!(bicim(b"<html>oturum</html>"), "diger");
        assert!(pdf_yap(b"<html>oturum</html>").is_err());
    }

    #[test]
    fn evrak_dosya_grubu() {
        // Keşif (15.12.2026): dosyanın kendisi, görevsizlikle gelen önceki dosya, iki tevzi dosyası.
        let g = ["2023/41(Hukuk Dava Dosyası)", "2022/7(Hukuk Dava Dosyası)", "2022/900(Hukuk Tevzi Dosyası)", "2023/41(Hukuk Dava Dosyası)"];
        assert_eq!(kendi_grubu("2023/41", g.iter().copied()).as_deref(), Some("2023/41(Hukuk Dava Dosyası)"));
        // Numara tutmazsa en çok evrakı olan grup (tevzi sayılmaz).
        assert_eq!(kendi_grubu("2023/41 E.", ["a(X)", "b(X)", "b(X)", "t(Hukuk Tevzi Dosyası)", "t(Hukuk Tevzi Dosyası)", "t(Hukuk Tevzi Dosyası)"].into_iter()).as_deref(), Some("b(X)"));
        assert_eq!(kendi_grubu("2023/41", ["", " "].into_iter()), None);
        assert_eq!(grup_etiketi("2022/7(Hukuk Dava Dosyası)"), "2022/7 (Hukuk Dava Dosyası)");
        // Düzleştirme grup adını evraka yazar.
        let v = json!({"tumEvraklar": {"2022/7(Hukuk Dava Dosyası)": [{"birimEvrakNo": 3}], "2023/41(Hukuk Dava Dosyası)": [{"birimEvrakNo": 4}]}});
        let duz = crate::icra_tebligat::evraklari_duzle(&v);
        assert!(duz.iter().any(|e| e["birimEvrakNo"] == 3 && e["_grup"] == "2022/7(Hukuk Dava Dosyası)"), "{duz:?}");
    }
}

#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    use crate::icra_guncelle::{akis, Kapsam, Mod, SahteUyap, ARAMA};
    use crate::icra_veri::{dosya_kunyesi_kaydet, YargiTuru};
    use std::collections::HashMap;
    use std::sync::Arc;
    const ICERIK: &str = "GET view_document_brd.uyap";
    const EK: &str = "Kararla İlişkili Tensip - Genel Haciz Talebi-";
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    let kunye = json!({"dosyaId": "eb-1", "dosyaNo": "2026/981", "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35, "dosyaTur": "İcra Dosyası",
                       "birimAdi": "Belge Deposu Denemesi İcra Dairesi", "birimId": 98461, "dosyaAcilisTarihi": "01.10.2026"});
    let (d, _) = dosya_kunyesi_kaydet(c, &kunye, Some(YargiTuru::Icra.kod())).unwrap();
    let udf = |alan: &str, deger: &str| {
        crate::udf_oku::deneme_udf(&format!(
            "<template format_id=\"1.7\"><content><![CDATA[{alan}]]></content><elements><field fieldName=\"{alan}\" startOffset=\"0\" length=\"{}\"/></elements><data><{alan}><![CDATA[{deger}]]></{alan}></data></template>",
            alan.len()
        ))
    };
    let belgeler: Arc<HashMap<&'static str, Vec<u8>>> = Arc::new(HashMap::from([
        ("e10", udf("talepAciklama", "Borçlunun bankalardaki hak ve alacaklarına haciz konulmasını talep ederim.")),
        ("e11", udf("kararAciklama", "Dosya ve 10/11/2026 tarihli talep incelendi. 1-Borçlunun bankalardaki hak ve alacaklarına haciz konulması talebinin KABULÜNE İİK. 16. Maddesi uyarınca karar verildi.")),
        ("e20", udf("talepAciklama", "34ABC123 plakalı araca haciz konulmasını talep ederim.")),
        ("e21", udf("kararAciklama", "Dosya ve 20/11/2026 tarihli talep incelendi. 1-34ABC123 plakalı araca HACİZ konulması talebinin REDDİNE, borçlu adına kayıtlı araç bulunmadığından İİK. 16. Maddesi uyarınca karar verildi.")),
    ]));
    let satir = |no: i32, tur: &str, aciklama: &str, zaman: &str, ekler: Value| {
        json!({"birimEvrakNo": no, "evrakId": format!("e{no}"), "tur": tur, "aciklama": aciklama, "tip": "DOSYA", "onaylandigiTarih": zaman, "ekEvrakListesi": ekler})
    };
    // 1. liste: banka talebi (10) + ekinde kalem yazan tensip (11); araç talebi (20) tensipsiz.
    let liste1 = json!({"pageTotal": 1, "tumEvraklar": {"grup": [
        satir(10, "Avukat Portal Haciz Talebi", "Banka Haczi Talebi, ", "10/11/2026 09:00", json!([])),
        satir(11, "Tensip zaptı", "Karar/Kabul", "10/11/2026 15:00", json!([{"evrakId": "e11k", "sira": 1, "ekTuru": format!("{EK}Banka Haczi Talebi, ")}])),
        satir(20, "Avukat Portal Haciz Talebi", "Araç Haczi Talebi, ", "20/11/2026 09:00", json!([])),
    ]}});
    // 2. liste: araç talebinin tensibi geldi ama ekinde kalem yazmıyor (içi okununca bağlanır).
    let mut liste2 = liste1.clone();
    liste2["tumEvraklar"]["grup"].as_array_mut().unwrap().push(satir(21, "Tensip zaptı", "Karar/Ret", "21/11/2026 10:00", json!([])));
    let liste = Arc::new(std::sync::Mutex::new(liste1));
    let calis_h = |ist: BelgeIstegi, hafiza: bool| {
        if !hafiza {
            taze_sil(d);
        }
        let mut t = Arc::try_unwrap(Tarama::new(Mod::Dosya, Kapsam::default())).ok().unwrap();
        t.mola_her = 1000;
        {
            let mut g = t.inner.lock().unwrap();
            (g.dosya, g.dosya_taraf, g.dosya_tebligat, g.ptt_sorgusu, g.dosya_belge) = (Some(d), false, false, false, Some(ist));
        }
        let l = liste.clone();
        let mut u = SahteUyap::yeni(Box::new(move |uc: &str, g: &Value| {
            Ok(Some(match uc {
                ARAMA => json!([[{"dosyaId": "u-eb1", "dosyaNo": "2026/981", "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35,
                                   "dosyaTur": "İcra Dosyası", "birimAdi": "Belge Deposu Denemesi İcra Dairesi", "birimId": 98461}], 1]),
                evrak_toplu::EVRAK_LISTESI => l.lock().unwrap().clone(),
                evrak_toplu::DOC_VIEWER_HAZIRLIK => json!({}),
                crate::icra_kesinlestirme::KESINLESEN_LISTESI => json!([]),
                _ => return Err(format!("beklenmeyen istek: {uc} {g}")),
            }))
        }));
        let b = belgeler.clone();
        u.indir_yanit = Box::new(move |p| Ok((200, b.get(p.get("evrakId").map(String::as_str).unwrap_or("")).cloned().unwrap_or_else(|| b"<html>yok</html>".to_vec()))));
        let r = rt.block_on(akis(&t, &u));
        let sonuc = t.inner.lock().unwrap().belge_sonuc.clone();
        (r, u, sonuc)
    };
    let calis = |ist: BelgeIstegi| calis_h(ist, false);
    let istekler = |u: &SahteUyap| (u.say(ARAMA), u.say(evrak_toplu::EVRAK_LISTESI), u.say(evrak_toplu::DOC_VIEWER_HAZIRLIK), u.say(ICERIK));
    let banka_tensip = BelgeIstegi { kalem: Some("banka".into()), tensip: true, ..Default::default() };

    // Liste hiç okunmamışken kayıtlı veriden: talep yok (arayüz işi başlatır).
    assert_eq!(cozumle(c, d, &banka_tensip).unwrap()["hedef"], "talep_yok");

    // 1) Banka talebinin tensibi: arama 1 + liste 1 + hazırlık 1 + tensip 1 = 4 istek; tensip kaydedilir, karar okunur.
    let (r, u, s) = calis(banka_tensip.clone());
    r.unwrap();
    assert_eq!(istekler(&u), (1, 1, 1, 1), "{:?}", u.cagrilar.lock().unwrap());
    assert_eq!((&s["durum"], &s["no"], &s["talep"]), (&json!("var"), &json!(11), &json!(10)), "{s}");
    let o = oku(c, d, 11).unwrap();
    assert_eq!((&o["var"], &o["bicim"]), (&json!(true), &json!("udf")), "{o}");
    assert!(o["metin"].as_str().unwrap().contains("KABULÜNE"), "{o}");
    assert_eq!(o["okunan"]["karar"], "kabul", "{o}");
    assert!(pdf(c, d, 11).unwrap()["pdf"].as_str().is_some_and(|p| !p.is_empty()));

    // 2) Yeniden: kayıtlı veriden 0 istekle (arayüz işi hiç başlatmaz).
    let z = cozumle(c, d, &banka_tensip).unwrap();
    assert_eq!((&z["hedef"], &z["no"], &z["belge"]["var"]), (&json!("evrak"), &json!(11), &json!(true)), "{z}");
    //    Talebin kendisi (tensip değil): kayıtlı değil.
    let z = cozumle(c, d, &BelgeIstegi { kalem: Some("banka".into()), ..Default::default() }).unwrap();
    assert_eq!((&z["no"], &z["belge"]["var"]), (&json!(10), &json!(false)), "{z}");

    // 3) Araç talebinin tensibi henüz yok: arama + liste = 2 istek, belge indirilmez.
    let arac_tensip = BelgeIstegi { talep_no: Some(20), tensip: true, ..Default::default() };
    let (r, u, s) = calis(arac_tensip.clone());
    r.unwrap();
    assert_eq!(istekler(&u), (1, 1, 0, 0));
    assert_eq!((&s["durum"], &s["talep"]), (&json!("tensip_yok"), &json!(20)), "{s}");

    // 4) Tensip geldi, ekinde kalem yok: bağsız tensip okunur (içindeki "20/11/2026 tarihli talep" ile bağlanır).
    *liste.lock().unwrap() = liste2;
    let (r, u, s) = calis(arac_tensip.clone());
    r.unwrap();
    assert_eq!(istekler(&u), (1, 1, 1, 1), "{:?}", u.cagrilar.lock().unwrap());
    assert_eq!((&s["durum"], &s["no"]), (&json!("var"), &json!(21)), "{s}");
    assert_eq!(oku(c, d, 21).unwrap()["okunan"]["karar"], "ret");

    // 5) Doğrudan evrak (UYAP kartından açılan işe bağlı talep): 4 istek; ikinci kez kayıtlı olduğundan belge istenmez.
    let (r, u, s) = calis(BelgeIstegi { evrak_no: Some(10), ..Default::default() });
    r.unwrap();
    assert_eq!((istekler(&u), &s["durum"]), ((1, 1, 1, 1), &json!("var")), "{s}");
    let (_, u, s) = calis(BelgeIstegi { evrak_no: Some(10), ..Default::default() });
    assert_eq!((istekler(&u).3, &s["durum"]), (0, &json!("var")));
    //    Listede olmayan evrak: hata, indirme yok.
    let (_, u, s) = calis(BelgeIstegi { evrak_no: Some(999), ..Default::default() });
    assert_eq!((istekler(&u).3, &s["durum"]), (0, &json!("hata")), "{s}");
    //    Bilinmeyen kalem: talep yok.
    let (_, _, s) = calis(BelgeIstegi { kalem: Some("tasinmaz".into()), tensip: true, ..Default::default() });
    assert_eq!(s["durum"], "talep_yok", "{s}");

    // 6) Liste hafızası: ilk belge 4 istek; 10 dakika içinde aynı dosyada başka belge yalnız 1 istek (arama, liste,
    //    hazırlık yok). Tensip kontrolü listeyi yine okur (arama yapılmaz).
    c.execute("DELETE FROM evrak_belge WHERE dosya_id = $1 AND birim_evrak_no IN (10, 20)", &[&d]).unwrap();
    let (r, u, s) = calis(BelgeIstegi { evrak_no: Some(10), ..Default::default() });
    r.unwrap();
    assert_eq!((istekler(&u), &s["durum"]), ((1, 1, 1, 1), &json!("var")), "{s}");
    let (r, u, s) = calis_h(BelgeIstegi { evrak_no: Some(20), ..Default::default() }, true);
    r.unwrap();
    assert_eq!((istekler(&u), &s["durum"]), ((0, 0, 0, 1), &json!("var")), "{s}");
    let (r, u, _) = calis_h(BelgeIstegi { talep_no: Some(20), tensip: true, ..Default::default() }, true);
    r.unwrap();
    assert_eq!(istekler(&u), (0, 1, 0, 0), "tensip kayıtlı: liste yeniden okunur, indirme yok");
    //    Hafızadaki kimlikle belge alınamazsa hafıza silinir.
    let (_, u, s) = calis_h(BelgeIstegi { evrak_no: Some(999), ..Default::default() }, true);
    assert_eq!((istekler(&u).3, &s["durum"]), (0, &json!("hata")), "listede yok: liste yeniden okunur, {s}");
    // 7) Yalnız liste ("Belgeler" bölümü): arama + liste, indirme yok.
    let (r, u, s) = calis(BelgeIstegi { liste: true, ..Default::default() });
    r.unwrap();
    assert_eq!((istekler(&u), &s["durum"], &s["sayi"]), ((1, 1, 0, 0), &json!("liste"), &json!(4)), "{s}");
    let l = dosya_evraklari(c, d).unwrap();
    let ev = l["evraklar"].as_array().unwrap();
    assert_eq!(ev.len(), 4);
    assert!(l["alim"].is_string());
    assert_eq!((&ev[0]["no"], &ev[0]["kayitli"]), (&json!(21), &json!(true)), "en yeni üstte; tensip büroda");
    assert!(ev.iter().any(|e| e["no"] == 20 && e["kayitli"] == true));
    taze_sil(d);
}
