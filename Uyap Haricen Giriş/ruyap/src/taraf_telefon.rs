//! Taraf telefonları (12.12.2026; şema 0051).
//!
//! Numara kişiye (`taraf`) bağlıdır: aynı borçlu bütün dosyalarında aynı numaraları görür. Bir tarafın birden çok
//! numarası olur, her birinin kısa açıklaması (cep, iş, eşi…) ve kaynağı (elle / görüşmeden) vardır. Yanlış numara
//! silinmez, "ulaşılamıyor" diye işaretlenir; işaret geri alınabilir. Görüşme notuna yazılan numara görüşülen tarafa
//! kendiliğinden eklenir (`icra_iletisim::ekle`).
//!
//! Uçlar (`icra_api`): `POST taraf_telefon {bag, numara, aciklama}`, `POST taraf_telefon_durum {id, ulasilamiyor}`,
//! `POST taraf_telefon_duzenle {id, numara, aciklama}` (numara ve açıklama düzeltilir; kullanıcı 14.12.2026).
//! Okuma dosya ayrıntısıyla gelir (`taraflar[].telefonlar`). UYAP'a istek gitmez.

use std::collections::HashMap;

use postgres::GenericClient;
use serde_json::{json, Value};

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// Yazılan numarayı saklama biçimine çevirir. Türkiye numarası 0 ile başlayan 11 hane olur ("+90 532 123 45 67",
/// "532 1234567", "0(532)123-45-67" → "05321234567"); başka ülke numarası "+" ile kalır.
pub fn numara_coz(s: &str) -> Result<String, String> {
    let s = s.trim();
    let arti = s.starts_with('+') || s.starts_with("00");
    let mut r: String = s.chars().filter(char::is_ascii_digit).collect();
    if s.starts_with("00") {
        r.drain(..2);
    }
    if s.chars().any(|c| c.is_alphabetic()) {
        return Err("Telefon numarasında harf olamaz.".into());
    }
    let tr = if arti {
        r.strip_prefix("90").filter(|x| x.len() == 10).map(|x| format!("0{x}"))
    } else if r.len() == 10 && !r.starts_with('0') {
        Some(format!("0{r}"))
    } else if r.len() == 12 && r.starts_with("90") {
        Some(format!("0{}", &r[2..]))
    } else if r.len() == 11 && r.starts_with('0') {
        Some(r.clone())
    } else {
        None
    };
    match tr {
        Some(t) => Ok(t),
        None if arti && (7..=15).contains(&r.len()) => Ok(format!("+{r}")),
        None => Err("Telefon numarası anlaşılamadı (ör. 0532 123 45 67).".into()),
    }
}

/// Ekranda ve raporda: "0532 123 45 67"; yabancı numara olduğu gibi.
pub fn numara_metni(n: &str) -> String {
    if n.len() == 11 && n.starts_with('0') && n.chars().all(|c| c.is_ascii_digit()) {
        format!("{} {} {} {}", &n[..4], &n[4..7], &n[7..9], &n[9..])
    } else {
        n.to_string()
    }
}

/// Dosya tarafı (`dosya_taraf.id`) için numara ekler. Numara o kişide zaten varsa yenisi yazılmaz; açıklaması boşsa
/// gelen açıklama yazılır. `{id, yeni}` döner.
pub fn ekle<C: GenericClient>(c: &mut C, bag: i64, numara: &str, aciklama: &str, kaynak: &str, ekleyen: &str) -> Result<Value, String> {
    let numara = numara_coz(numara)?;
    let aciklama: String = aciklama.trim().chars().take(100).collect();
    let taraf: i64 = c
        .query_opt("SELECT taraf_id FROM dosya_taraf WHERE id = $1", &[&bag])
        .map_err(hata)?
        .ok_or("Dosya tarafı bulunamadı.")?
        .get(0);
    let s = c
        .query_one(
            "INSERT INTO taraf_telefon (taraf_id, numara, aciklama, kaynak, ekleyen_ad) VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (taraf_id, numara) DO UPDATE
                SET aciklama = CASE WHEN taraf_telefon.aciklama = '' THEN EXCLUDED.aciklama ELSE taraf_telefon.aciklama END
             RETURNING id, (xmax = 0)",
            &[&taraf, &numara, &aciklama, &kaynak, &ekleyen],
        )
        .map_err(hata)?;
    Ok(json!({"id": s.get::<_, i64>(0), "yeni": s.get::<_, bool>(1), "numara": numara}))
}

/// Numarayı ve açıklamasını düzeltir (yanlış yazılan numara, eksik açıklama). Aynı kişide aynı numara başka kayıtta varsa
/// hata döner.
pub fn duzenle<C: GenericClient>(c: &mut C, id: i64, numara: &str, aciklama: &str) -> Result<Value, String> {
    let numara = numara_coz(numara)?;
    let aciklama: String = aciklama.trim().chars().take(100).collect();
    let cakisan = c
        .query_opt(
            "SELECT 1 FROM taraf_telefon p JOIN taraf_telefon q ON q.taraf_id = p.taraf_id AND q.id <> p.id WHERE p.id = $1 AND q.numara = $2",
            &[&id, &numara],
        )
        .map_err(hata)?;
    if cakisan.is_some() {
        return Err("Bu numara bu kişide zaten kayıtlı.".into());
    }
    let n = c.execute("UPDATE taraf_telefon SET numara = $2, aciklama = $3 WHERE id = $1", &[&id, &numara, &aciklama]).map_err(hata)?;
    if n == 0 {
        return Err("Numara bulunamadı.".into());
    }
    Ok(json!({"numara": numara}))
}

/// "Ulaşılamıyor" işareti koyar ya da kaldırır.
pub fn durum<C: GenericClient>(c: &mut C, id: i64, ulasilamiyor: bool, isaretleyen: &str) -> Result<Value, String> {
    let n = c
        .execute(
            "UPDATE taraf_telefon SET ulasilamiyor = CASE WHEN $2 THEN coalesce(ulasilamiyor, now()) END,
                    ulasilamiyor_isaretleyen = CASE WHEN $2 THEN $3 ELSE '' END WHERE id = $1",
            &[&id, &ulasilamiyor, &isaretleyen],
        )
        .map_err(hata)?;
    if n == 0 {
        return Err("Numara bulunamadı.".into());
    }
    Ok(Value::Null)
}

/// Dosyanın taraflarının numaraları, dosya tarafı kimliğine (`bag`) göre. Ulaşılabilen numaralar önce, sonra eskiden
/// yeniye.
pub fn dosya_telefonlari<C: GenericClient>(c: &mut C, dosya: i64) -> Result<HashMap<i64, Vec<Value>>, String> {
    let mut m: HashMap<i64, Vec<Value>> = HashMap::new();
    for s in c
        .query(
            "SELECT dt.id, p.id, p.numara, p.aciklama, p.kaynak, p.ekleyen_ad, to_char(p.olusturulma, 'DD.MM.YYYY'),
                    to_char(p.ulasilamiyor, 'DD.MM.YYYY'), p.ulasilamiyor_isaretleyen
               FROM dosya_taraf dt JOIN taraf_telefon p ON p.taraf_id = dt.taraf_id
              WHERE dt.dosya_id = $1 ORDER BY dt.id, p.ulasilamiyor IS NOT NULL, p.id",
            &[&dosya],
        )
        .map_err(hata)?
    {
        let numara: String = s.get(2);
        m.entry(s.get(0)).or_default().push(json!({
            "id": s.get::<_, i64>(1), "numara": numara, "metin": numara_metni(&numara), "aciklama": s.get::<_, String>(3),
            "kaynak": s.get::<_, String>(4), "ekleyen": s.get::<_, String>(5), "eklendi": s.get::<_, String>(6),
            "ulasilamiyor": s.get::<_, Option<String>>(7), "isaretleyen": s.get::<_, String>(8),
        }));
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numara_bicimleri() {
        for (girdi, beklenen) in [
            ("0532 123 45 67", "05321234567"),
            ("+90 532 123 45 67", "05321234567"),
            ("0090 (532) 123-45-67", "05321234567"),
            ("532 1234567", "05321234567"),
            ("905321234567", "05321234567"),
            ("0 312 444 55 66", "03124445566"),
            ("+49 30 1234567", "+49301234567"),
        ] {
            assert_eq!(numara_coz(girdi).as_deref(), Ok(beklenen), "{girdi}");
        }
        for kotu in ["", "123", "0532 ABC 45 67", "05321234567890123", "1234567"] {
            assert!(numara_coz(kotu).is_err(), "{kotu}");
        }
        assert_eq!(numara_metni("05321234567"), "0532 123 45 67");
        assert_eq!(numara_metni("+49301234567"), "+49301234567");
    }
}
