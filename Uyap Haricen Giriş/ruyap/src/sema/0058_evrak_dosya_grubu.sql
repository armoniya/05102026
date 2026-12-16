-- Evrakın UYAP evrak listesindeki dosya grubu (15.12.2026; plan: docs/claude-notlar/planlar/dava-dosya-penceresi.md,
-- Aşama 2). `list_dosya_evraklar` yanıtı evrakı dosyaya göre gruplar: {"<no>(<tür>)": [evrak]}. Dava dosyasında
-- görevsizlik / yetkisizlikle gelen önceki dosyanın ve tevzi dosyalarının evrakı kendi grubundadır (keşif: 325 evrakın
-- 288'i dosyanın, 33'ü önceki dosyanın, 4'ü iki tevzi dosyasının). Dosya penceresi bu evrakı ayrı grupta gösterir.
-- Boş: grup bilinmiyor (bu sütundan önce alınmış liste).
ALTER TABLE evrak ADD COLUMN dosya_grubu varchar(120) NOT NULL DEFAULT '';
