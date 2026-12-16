//! Portaldan gönderilen talebin Taleplerim'e düşmesi (07.12.2026, kullanıcı: "Talep uyapa düştüğünde taleplerim
//! kısmına otomatik düşmesin mi?"). Kullanıcı talebi programın vekil sunucusu üzerinden açılan UYAP portalında
//! gönderdiğinde (`avukatIcraTalepEvrakiGonder.ajx`, UYAP "success" dedi) gönderim büro veritabanına yazılır
//! (`haciz_talebi_gonderim`, kalem `portal`). Taleplerim bunu "Programdan / portaldan (UYAP evrak listesinde henüz
//! görülmedi)" satırı olarak gösterir; dosyanın evrak listesi sonradan alınınca evrak listesindeki talep satırı onun
//! yerini alır. UYAP'a hiçbir ek istek atılmaz: yalnız zaten geçen istek ve yanıt okunur.
//!
//! Dosya eşlemesi: portal isteğinde yalnız UYAP dosya kimliği (`dosyaId`) var; kimlik oturuma bağlı olabildiği için
//! önce portal yanıtlarından (dosya arama sonuçları vb.) öğrenilen kimlik → (birim, dosya no) eşlemesi, sonra
//! veritabanında kayıtlı kimlik kullanılır. Eşlenemezse yazılmaz.
//!
//! Programın kendi gönderdiği talepler (dosya penceresi, kesinleştirme, Mernis) vekil sunucudan geçmez; onlar kendi
//! işlerinde yazılır, burada ikinci kez yazılmaz.

use std::collections::HashMap;

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::Value;

/// Portalın talep gönderme ucu.
pub const GONDER_UCU: &str = "avukatIcraTalepEvrakiGonder.ajx";

/// Portal yanıtlarından öğrenilen UYAP dosya kimliği → (UYAP birim kimliği, dosya no, dosya tür kodu). Yalnız bellekte.
static KUNYELER: Lazy<Mutex<HashMap<String, (String, String, i32)>>> = Lazy::new(|| Mutex::new(HashMap::new()));
const KUNYE_SINIR: usize = 50_000;

fn yol_sonu(path: &str, son: &str) -> bool {
    path.split('?').next().unwrap_or("").trim_end_matches('/').ends_with(son)
}

fn metin(v: &Value, a: &str) -> String {
    match v.get(a) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// JSON yanıtında `dosyaId` + `dosyaNo` + `birimId` taşıyan nesneleri öğrenir (derinlik sınırlı). Yanıt değişmez.
pub fn kunye_ogren(path: &str, status: u16, body: &[u8]) {
    if status != 200 || !yol_sonu(path, ".ajx") || body.len() > 20 * 1024 * 1024 || !body.windows(7).any(|w| w == b"dosyaNo") {
        return;
    }
    let Ok(v) = serde_json::from_slice::<Value>(body) else { return };
    let mut bulunan: Vec<(String, (String, String, i32))> = Vec::new();
    fn gez(v: &Value, derinlik: usize, out: &mut Vec<(String, (String, String, i32))>) {
        if derinlik > 6 || out.len() > 10_000 {
            return;
        }
        match v {
            Value::Array(a) => a.iter().for_each(|x| gez(x, derinlik + 1, out)),
            Value::Object(o) => {
                let (id, no, birim) = (metin(v, "dosyaId"), metin(v, "dosyaNo"), metin(v, "birimId"));
                if !id.is_empty() && id.len() <= 255 && !no.is_empty() && no.len() <= 60 && !birim.is_empty() && birim.len() <= 60 {
                    let tur = v.get("dosyaTurKod").and_then(Value::as_i64).map(|t| t as i32).unwrap_or(-1);
                    out.push((id, (birim, no, tur)));
                }
                o.values().for_each(|x| gez(x, derinlik + 1, out));
            }
            _ => {}
        }
    }
    gez(&v, 0, &mut bulunan);
    if bulunan.is_empty() {
        return;
    }
    let mut m = KUNYELER.lock();
    if m.len() + bulunan.len() > KUNYE_SINIR {
        m.clear();
    }
    m.extend(bulunan);
}

/// `multipart/form-data` gövdesinin metin alanları (dosya parçaları atlanır).
pub fn alanlar(content_type: &str, body: &[u8]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Some(sinir) = content_type
        .split(';')
        .map(str::trim)
        .find_map(|p| p.strip_prefix("boundary="))
        .map(|s| s.trim_matches('"'))
        .filter(|s| !s.is_empty())
    else {
        return out;
    };
    let ayrac = format!("--{sinir}").into_bytes();
    let mut parcalar: Vec<&[u8]> = Vec::new();
    let mut kalan = body;
    while let Some(i) = bul(kalan, &ayrac) {
        parcalar.push(&kalan[..i]);
        kalan = &kalan[i + ayrac.len()..];
    }
    for p in parcalar.into_iter().skip(1) {
        let p = p.strip_prefix(b"\r\n").unwrap_or(p);
        let Some(i) = bul(p, b"\r\n\r\n") else { continue };
        let basliklar = String::from_utf8_lossy(&p[..i]).to_string();
        let mut deger = &p[i + 4..];
        deger = deger.strip_suffix(b"\r\n").unwrap_or(deger);
        let Some(cd) = basliklar.lines().find(|l| l.to_ascii_lowercase().starts_with("content-disposition:")) else { continue };
        if cd.contains("filename=") || deger.len() > 512 * 1024 {
            continue;
        }
        let Some(ad) = cd.split(';').map(str::trim).find_map(|x| x.strip_prefix("name=")).map(|s| s.trim_matches('"').to_string()) else { continue };
        out.insert(ad, String::from_utf8_lossy(deger).to_string());
    }
    out
}

fn bul(h: &[u8], n: &[u8]) -> Option<usize> {
    if n.is_empty() || h.len() < n.len() {
        return None;
    }
    h.windows(n.len()).position(|w| w == n)
}

/// Yakalanan gönderim.
#[derive(Debug, Clone, PartialEq)]
pub struct Gonderim {
    pub uyap_dosya_id: String,
    pub kisi_kurum_id: Option<i64>,
    /// Talep grubu: 0 haciz, 1 tebligat, 2 genel.
    pub grup: String,
    /// Talep adları (virgülle).
    pub konu: String,
    pub mesaj: String,
}

/// UYAP'ın kabul ettiği portal talep gönderimi mi; öyleyse ayrıntıları.
pub fn gonderim_coz(path: &str, method: &str, status: u16, istek_turu: &str, istek: &[u8], yanit: &[u8]) -> Option<Gonderim> {
    if method != "POST" || status != 200 || !yol_sonu(path, GONDER_UCU) {
        return None;
    }
    let y: Value = serde_json::from_slice(yanit).ok()?;
    if metin(&y, "type") != "success" {
        return None;
    }
    let a = alanlar(istek_turu, istek);
    let uyap_dosya_id = a.get("dosyaId").map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s.len() <= 255)?;
    let adlar: Vec<String> = a
        .get("talepBilgileri")
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .map(|r| metin(r, "talepAdi"))
        .filter(|s| !s.is_empty())
        .collect();
    Some(Gonderim {
        uyap_dosya_id,
        kisi_kurum_id: a.get("kisiKurumId").and_then(|s| s.trim().parse().ok()),
        grup: a.get("talepGrupId").map(|s| s.trim().to_string()).filter(|s| s.len() <= 4).unwrap_or_default(),
        konu: adlar.join(", ").chars().take(400).collect(),
        mesaj: crate::icra_kesinlestirme::html_temizle(&metin(&y, "message")).chars().take(1000).collect(),
    })
}

/// Vekil sunucudan geçen isteği inceler; portal talep gönderimiyse arka planda veritabanına yazar. Yanıtı geciktirmez.
/// `avukat`: isteğin gittiği avukat oturumunun anahtarı (UYAP avukat kimliği; çok avukatlı oturum, 14.12.2026). None:
/// tek avukatlı büro — kayıttaki avukatı veritabanı kuralı doldurur (şema 0055).
pub fn yakala(path: &str, method: &str, status: u16, istek_turu: &str, istek: &[u8], yanit: &[u8], hesap: Option<String>, avukat: Option<String>) {
    kunye_ogren(path, status, yanit);
    let Some(g) = gonderim_coz(path, method, status, istek_turu, istek, yanit) else { return };
    let kunye = KUNYELER.lock().get(&g.uyap_dosya_id).cloned();
    tokio::spawn(async move {
        if let Err(e) = yaz(g, kunye, hesap.unwrap_or_default(), avukat).await {
            eprintln!("[portal_talep] gönderim yazılamadı: {e}");
        }
    });
}

async fn yaz(g: Gonderim, kunye: Option<(String, String, i32)>, yazan: String, avukat: Option<String>) -> Result<(), String> {
    let dosya = crate::icra_guncelle::uyap_kimliginden_dosya(g.uyap_dosya_id.clone(), kunye).await?;
    crate::icra_guncelle::vt(move |c| kaydet_avukatli(c, dosya, &g, &yazan, avukat.as_deref())).await
}

/// Gönderimi yazar (dosyanın borçlusu UYAP kimliğiyle bulunursa ona bağlanır).
pub fn kaydet<C: postgres::GenericClient>(c: &mut C, dosya: i64, g: &Gonderim, yazan: &str) -> Result<(), String> {
    kaydet_avukatli(c, dosya, g, yazan, None)
}

/// [`kaydet`], gönderen avukatın oturum anahtarıyla (verilmezse / kaydı yoksa veritabanı kuralı doldurur).
pub fn kaydet_avukatli<C: postgres::GenericClient>(c: &mut C, dosya: i64, g: &Gonderim, yazan: &str, avukat: Option<&str>) -> Result<(), String> {
    let hata = |e: postgres::Error| e.to_string();
    let bag: Option<i64> = match g.kisi_kurum_id {
        Some(k) => c
            .query_opt(
                "SELECT id FROM dosya_taraf WHERE dosya_id = $1 AND rol = 'borclu' AND uyap_kisi_kurum_id = $2 ORDER BY id LIMIT 1",
                &[&dosya, &k],
            )
            .map_err(hata)?
            .map(|s| s.get(0)),
        None => None,
    };
    let yazan: String = yazan.chars().take(200).collect();
    c.execute(
        "INSERT INTO haciz_talebi_gonderim (dosya_id, dosyataraf_id, kalem, konu, konu_anahtari, sonuc, mesaj, yazan, avukat_id)
         VALUES ($1, $2, 'portal', $3, $4, 'gonderildi', $5, $6, (SELECT id FROM avukat WHERE uyap_avukat_id = $7))",
        &[&dosya, &bag, &g.konu, &g.grup, &g.mesaj, &yazan, &avukat],
    )
    .map_err(hata)?;
    Ok(())
}

/// Talep grubunun Taleplerim'deki türü.
pub fn grup_turu(grup: &str) -> &'static str {
    match grup {
        "0" => "Haciz talebi",
        "1" => "Tebligat talebi",
        _ => "Genel talep",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn govde(sinir: &str) -> Vec<u8> {
        let mut b = Vec::new();
        let mut parca = |ad: &str, dosya: Option<&str>, deger: &[u8]| {
            b.extend_from_slice(format!("--{sinir}\r\n").as_bytes());
            match dosya {
                Some(f) => b.extend_from_slice(format!("Content-Disposition: form-data; name=\"{ad}\"; filename=\"{f}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes()),
                None => b.extend_from_slice(format!("Content-Disposition: form-data; name=\"{ad}\"\r\n\r\n").as_bytes()),
            }
            b.extend_from_slice(deger);
            b.extend_from_slice(b"\r\n");
        };
        parca("file_1", Some("talep.udf"), b"PK\x03\x04\r\n\r\nikili");
        parca("dosyaId", None, b"abc+/=");
        parca("kisiKurumId", None, b"502");
        parca("talepGrupId", None, b"2");
        parca("talepBilgileri", None, "[{\"talepKodu\":13,\"talepAdi\":\"Dosya Hesabının Yapılması\"},{\"talepAdi\":\"Avansın İadesi\"}]".as_bytes());
        b.extend_from_slice(format!("--{sinir}--\r\n").as_bytes());
        b
    }

    #[test]
    fn cozumleme() {
        let s = "----WebKitFormBoundaryX1";
        let tur = format!("multipart/form-data; boundary={s}");
        let a = alanlar(&tur, &govde(s));
        assert_eq!(a.get("dosyaId").map(String::as_str), Some("abc+/="));
        assert!(!a.contains_key("file_1"), "dosya parçası atlanır");
        let ok = r#"{"type":"success","message":"<b>Evrak</b> gönderildi."}"#.as_bytes();
        let g = gonderim_coz("/avukatIcraTalepEvrakiGonder.ajx", "POST", 200, &tur, &govde(s), ok).unwrap();
        assert_eq!(
            g,
            Gonderim {
                uyap_dosya_id: "abc+/=".into(),
                kisi_kurum_id: Some(502),
                grup: "2".into(),
                konu: "Dosya Hesabının Yapılması, Avansın İadesi".into(),
                mesaj: "Evrak gönderildi.".into()
            }
        );
        // UYAP kabul etmedi / başka uç / GET: yakalanmaz.
        assert!(gonderim_coz("/avukatIcraTalepEvrakiGonder.ajx", "POST", 200, &tur, &govde(s), br#"{"type":"error","message":"x"}"#).is_none());
        assert!(gonderim_coz("/avukatIcraTalepEvrakiHazirla.ajx", "POST", 200, &tur, &govde(s), ok).is_none());
        assert!(gonderim_coz("/avukatIcraTalepEvrakiGonder.ajx", "GET", 200, &tur, &govde(s), ok).is_none());
        assert!(gonderim_coz("/avukatIcraTalepEvrakiGonder.ajx", "POST", 500, &tur, &govde(s), ok).is_none());
    }

    #[test]
    fn kunye() {
        let y = br#"[[{"dosyaId":"q1==","dosyaNo":"2026/379","birimId":"1001","dosyaTurKod":35},{"dosyaId":"q2=="}],1]"#;
        kunye_ogren("search_phrase_detayli.ajx", 200, y);
        assert_eq!(KUNYELER.lock().get("q1==").cloned(), Some(("1001".into(), "2026/379".into(), 35)));
        assert!(KUNYELER.lock().get("q2==").is_none(), "dosya no / birim yoksa öğrenilmez");
    }
}
