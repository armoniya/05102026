---
name: buro-db-inceleme
description: "Büro veritabanını canlıya dokunmadan incelemenin yolu (yedeği geçici PostgreSQL'e aç) ve bu makinedeki araç tuzakları"
metadata:
  node_type: memory
  type: reference
  originSessionId: a52dbb5b-d852-4b62-98a7-e7741f881b39
  modified: 2026-11-28T17:48:38.807Z
---

Büro veritabanında toplu sayım / analiz gerekirse canlı sunucuya bağlanma; günlük yedeği geçici bir örneğe aç (28.11.2026'da böyle yapıldı, 1 dakikadan kısa sürüyor):

1. Yedekler: `%LOCALAPPDATA%\CokluUyap\yedek\cokluuyap_YYYYMMDD.dump` (pg_dump -Fc, günlük).
2. Araçlar: `C:\Users\WN10~1\AppData\Local\UyapIcra\pgsql\bin` (psql, initdb, pg_ctl, pg_restore; PostgreSQL 18). **Kısa yol şart**: "WİN10" içeren yolla initdb "invalid byte sequence for encoding UTF8" verir.
3. `initdb -D C:/dev/<ad>/veri -U postgres -A trust -E UTF8 --locale=C --no-instructions`, `pg_ctl -D … -l … -o "-p 54555 -c listen_addresses=127.0.0.1" -w start` (çıktıyı dosyaya yönlendir), `create database kopya`, `pg_restore -d kopya --no-owner --no-privileges <yedek>`.
4. Sorguları dosyaya yaz, `PGCLIENTENCODING=UTF8 psql -f` ile çalıştır (komut satırındaki Türkçe karakterler bozuluyor).
5. İş bitince `pg_ctl stop` ve klasörü sil (kişisel veri kopyası kalmasın).

Tuzaklar:
- `veritabani::baslat()` bekleyen şema göçlerini uygular; canlı veritabanına karşı güncel kaynaktan derlenmiş test / araç çalıştırma (onaysız şema değişikliği olur).
- Canlı veritabanı parolası DPAPI ile korunuyor (`veritabani.json`); yerel API (`/__cu__/veri/…`, `x-uyap-local-token`, yanıt `{ok, veri}`) hazır sayımlar için yeterli.
- Yerel iş durumu (`GET /__uyap_agent__/icra_guncelle`): `mesaj`, `rapor`, `uyarilar`, `kapsam`, `dosya_etiket` alanları borçlu adı ve dosya numarası taşır (mesaj adla BAŞLAR). Yalnız sayısal alanları yazdır (`i`, `toplam`, `sorgu_yapilan`, `aralik_sn`, `kalan_sn`, `durum`, `mod`); 29.11.2026'da rakam maskesiyle `mesaj` yazdırınca ad sızdı.
- Serbest metin alanlarını (evrak açıklaması, iş başlığı) örneklerken ad ve kimlik çıkar; maske yalnız BÜYÜK HARF yakalarsa baş harfi büyük adlar sızar. Mümkünse serbest metni hiç yazdırma, kalıp say.
- Uçtan uca test (`veritabani::tests::uctan_uca`) BAŞARISIZ olursa açtığı geçici PostgreSQL kapanmaz (`%TEMP%\CU…\…\pgdata`, port 54330+). Çıktı boruya (`| grep`) bağlıysa komut asılı kalır ve hiçbir satır görünmez (29.11'de 9 dakika "takıldı" sandım). Çıktıyı DOSYAYA yaz (`> C:\dev\e2e.log 2>&1`), sonra oku; kalan örnekleri `pg_ctl -D <o klasör> -m fast stop` ile kapat. Canlı örnek 54329'dur (`%LOCALAPPDATA%\CokluUyap\pgdata`): ona dokunma.
- Yedeğin geçici kopyasında yeni kodu denemek için: `veritabani::sema_uygula(&mut istemci)` bekleyen şemaları KOPYAYA uygular; `#[ignore]` test `icra_haciz_kayit::tests::gercek_kopya` (`CU_KOPYA_PG`, `CU_ORNEK_LISTE`, `CU_BUGUN`) bunu yapıp yalnız sayı yazdırır.
- Bash aracında komut yaklaşık 8 KB'yi geçince kesiliyor (heredoc yarım kalır, "unexpected EOF"). Uzun betiği Write ile dosyaya yaz, sonra çalıştır.

İlgili: [[buro-veritabani-plani]], [[haciz-talebi-takibi]].
