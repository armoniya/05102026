//! Büroya alınmayacak icra dosyaları (05.12.2026, kullanıcı isteği: "bu bilgisayarda banka alacakları icra müdürlükleri,
//! abonelik sözleşmesi icra müdürlükleri, merkezi takip sistemi (MTS) dosyalarını almak istemiyorum").
//!
//! Kural büro veritabanında (`buro_ayar`, anahtar `dosya_haric`) durur: icra dairesi adında geçen ifadeler ve MTS
//! dosyalarını alma. Kullanıcı kararları (05.12.2026): alacaklı kuralı yok (arama sonucunda alacaklı adı gelmez; ek
//! istek gerekir); kurala uyan ve büroda ZATEN kayıtlı dosyalara dokunulmaz, kural yalnız yeni eklemeyi engeller.
//!
//! Kullanıldığı yerler: "Dosya ara ve ekle" listesinde kurala takılan dosya işaretlenir (yine de elle seçilebilir);
//! toplu "Dosya listesi" taramasında kurala takılan YENİ dosya veritabanına yazılmaz.

use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_tebligat::tr_kucuk;

const ANAHTAR: &str = "dosya_haric";
const EN_COK_IFADE: usize = 2000;
const IFADE_UZUNLUGU: usize = 150;

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Kural {
    /// Alınmayacak icra daireleri: tam adlarıyla (05.12.2026: "Dosya ara ve ekle"deki onay kutulu daire listesinden;
    /// büyük / küçük harf ve Türkçe harf farkı gözetilmez).
    pub daireler: Vec<String>,
    /// MTS (Merkezi Takip Sistemi) dosyaları alınmaz.
    pub mts: bool,
}

impl Kural {
    /// Dosya bu kurala takılıyorsa nedeni.
    pub fn neden(&self, birim_adi: &str, tur: &str) -> Option<String> {
        if self.mts && crate::icra_api::mts_mi(0, tur) {
            return Some("MTS dosyası".into());
        }
        let ad = tr_kucuk(birim_adi);
        self.daireler
            .iter()
            .find(|x| !x.trim().is_empty() && ad.trim() == tr_kucuk(x.trim()).trim())
            .map(|x| format!("icra dairesi: \"{}\"", x.trim()))
    }

    pub fn json(&self) -> Value {
        json!({"daireler": self.daireler, "mts": self.mts})
    }
}

/// Kayıtlı değerden kural (yoksa varsayılan). Bozuk alan varsayılana düşer.
pub fn coz(v: &Value) -> Kural {
    if !v.is_object() {
        return Kural::default();
    }
    let d = Kural::default();
    Kural {
        daireler: v["daireler"]
            .as_array()
            .map(|a| a.iter().filter_map(Value::as_str).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
            .unwrap_or(d.daireler),
        mts: v["mts"].as_bool().unwrap_or(d.mts),
    }
}

pub fn oku<C: GenericClient>(c: &mut C) -> Result<Kural, String> {
    let v = c.query_opt("SELECT deger FROM buro_ayar WHERE anahtar = $1", &[&ANAHTAR]).map_err(hata)?.map(|s| s.get::<_, Value>(0));
    Ok(v.map(|v| coz(&v)).unwrap_or_default())
}

/// `GET /__cu__/veri/dosya_haric`.
pub fn ayar<C: GenericClient>(c: &mut C) -> Result<Value, String> {
    Ok(oku(c)?.json())
}

/// `POST /__cu__/veri/dosya_haric {daireler: [metin], mts: bool}`.
pub fn ayar_yaz<C: GenericClient>(c: &mut C, g: &Value) -> Result<Value, String> {
    let dizi = g["daireler"].as_array().ok_or("İcra dairesi listesi gelmedi.")?;
    let mut daireler: Vec<String> = Vec::new();
    for x in dizi {
        let s = x.as_str().ok_or("İcra dairesi ifadesi metin olmalı.")?.trim();
        if s.is_empty() {
            continue;
        }
        if s.chars().count() > IFADE_UZUNLUGU {
            return Err(format!("İfade çok uzun (en çok {IFADE_UZUNLUGU} harf): {s}"));
        }
        if !daireler.iter().any(|d| tr_kucuk(d) == tr_kucuk(s)) {
            daireler.push(s.to_string());
        }
    }
    if daireler.len() > EN_COK_IFADE {
        return Err(format!("En çok {EN_COK_IFADE} ifade girilebilir."));
    }
    let k = Kural { daireler, mts: g["mts"].as_bool().ok_or("MTS seçimi gelmedi.")? };
    c.execute(
        "INSERT INTO buro_ayar (anahtar, deger) VALUES ($1, $2)
         ON CONFLICT (anahtar) DO UPDATE SET deger = EXCLUDED.deger, guncellendi = now()",
        &[&ANAHTAR, &k.json()],
    )
    .map_err(hata)?;
    Ok(k.json())
}

#[cfg(test)]
mod testler {
    use super::*;

    #[test]
    fn kural_uygular() {
        // Varsayılan kural boş (05.12.2026: program başka bürolarda da kullanılır; her büro kendi kuralını kurar).
        assert_eq!(Kural::default(), Kural { daireler: vec![], mts: false });
        let k = Kural { daireler: vec!["İstanbul Banka Alacakları İcra Müdürlüğü".into(), "Ankara Abonelik Sözleşmesi İcra Dairesi".into()], mts: true };
        assert_eq!(k.neden("İstanbul Banka Alacakları İcra Müdürlüğü", "İcra Dosyası").as_deref(), Some("icra dairesi: \"İstanbul Banka Alacakları İcra Müdürlüğü\""));
        assert!(k.neden("ISTANBUL BANKA ALACAKLARI ICRA MUDURLUGU", "İcra Dosyası").is_some(), "Türkçe harf / büyük harf farkı");
        assert!(k.neden("Ankara Abonelik Sözleşmesi İcra Dairesi", "").is_some());
        assert_eq!(k.neden("Çeşme İcra Dairesi", "MTS").as_deref(), Some("MTS dosyası"));
        assert_eq!(k.neden("Çeşme İcra Dairesi", "İcra Dosyası"), None);
        assert_eq!(k.neden("Ankara Abonelik Sözleşmesi İcra Dairesi 2", ""), None, "tam ad: benzer adlı daire çıkmaz");
        let k = Kural { daireler: vec![], mts: false };
        assert_eq!(k.neden("İstanbul Banka Alacakları İcra Müdürlüğü", "MTS"), None);
    }

    #[test]
    fn kayittan_cozer() {
        assert_eq!(coz(&Value::Null), Kural::default());
        assert_eq!(coz(&json!({"daireler": [" Banka ", ""], "mts": false})), Kural { daireler: vec!["Banka".into()], mts: false });
        assert_eq!(coz(&json!({"mts": false})).daireler, Kural::default().daireler);
    }
}
