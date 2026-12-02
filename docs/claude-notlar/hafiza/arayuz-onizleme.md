---
name: arayuz-onizleme
description: "İcra sayfasını GERÇEK veriyle ama canlıya ve UYAP'a dokunmadan çizme: yedek kopyası + önizleme sunucusu (cargo test) + araclar/icra_onizleme.py; tarayıcı sınamaları"
metadata:
  node_type: memory
  type: reference
  originSessionId: a52dbb5b-d852-4b62-98a7-e7741f881b39
  modified: 2026-11-29T01:22:54.300Z
---

Arayüz değişikliğini kullanıcının gördüğü veriyle görmek için (29.11.2026'da kuruldu, çalışıyor):

1. Yedeği geçici PostgreSQL'e aç ([[buro-db-inceleme]]; port 54555, veritabanı `kopya`).
2. Önizleme sunucusu (yerel veri uçlarını kopyadan yanıtlar; bekleyen şemaları ve açılıştaki rol / bağ hesabını KOPYAYA uygular):
   `CU_KOPYA_PG="host=127.0.0.1 port=54555 user=postgres dbname=kopya" CU_ONIZLEME_SN=3400 cargo test --lib icra_api::onizleme::sunucu -- --ignored --nocapture > C:\dev\onizleme.log 2>&1` (arka planda; "önizleme sunucusu hazır" satırını bekle; `curl http://127.0.0.1:8899/dur` kapatır).
3. `python araclar/icra_onizleme.py <depo DIŞI çıktı klasörü> [adım.py] [--mobil 1] [--tema koyu]`: başsız tarayıcı, sahte kabuk, `icra.js` + `tema.css`; `/__cu__/veri/…` sunucuya gider, `/__uyap_agent__/…` sahte (hiçbir iş başlamaz). Adımsız çalışınca bütün sekmeleri gezer, `dokum.txt`'ye görünen düğmeleri (ad + ipucu) yazar. Adım betiği: `adim(s, cek, yaz)`.

Tuzaklar:
- Sunucu çalışırken `cargo test` test exe'sini yeniden yazamaz (Windows kilidi): önce `/dur`.
- Ekran görüntülerinde gerçek ad / TCKN var: çıktı klasörü depo dışında, görüntüler paylaşılmaz, adlar yinelenmez. Döküme yalnız denetim adı ve sayılı kutu metni yaz.
- Uçtan uca test başarısız olursa geçici PostgreSQL sızar (54330+): süreç komut satırından `-D` klasörünü bul, `pg_ctl -D … -m fast stop`.
- Yama betiklerini Bash heredoc ile yazma (`\\n`, `\'` bozulur; bu gece iki kez daha düştüm): Write ile dosyaya yaz. Ortak yardımcı kalıbı: tek eşleşme zorunlu `rep(eski, yeni)`.
- Bash aracında çift tırnak içinde `\\$degisken` de bozulur (`\$` kalır, değişken açılmaz; 29.11.2026'da üç komut boşa gitti): Windows yoluna alt klasör eklerken `cygpath -m` + `/` kullan (`"$SW/$k"`).

Tarayıcı sınamaları (sahte uçlar, hızlı): `araclar/icra_dosya_listesi_test.py` (Dosya Listesi + Kesinleştirme), `araclar/icra_tebligatlar_test.py` (Tebligatlar + dokuz temada karşıtlık), `araclar/icra_sorgu_sekmesi_test.py`. Hepsi `python <test> uyap_core/enjekte/icra.js <çıktı> uyap_core/enjekte/tema.css`. `icra_suzgec_test.py` eskidi (Süreçler; çalışmıyor).

İlgili: [[arayuz-sozlugu]], [[duzeltmeyi-dogrula]], [[canli-kart-deneme]].
