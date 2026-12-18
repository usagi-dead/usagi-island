# Подпись кода (Code Signing) через SignPath.io

Чтобы Windows SmartScreen не показывал предупреждение «Система защитила ваш компьютер» при запуске `usagi-island.exe` у других пользователей, проект подготовлен к бесплатной официальной подписи кода для Open Source через **[SignPath.io](https://signpath.io/)**.

## Как подключить за 3 шага

1. **Подайте заявку на бесплатный Open Source план** на https://signpath.io/ (Foundation / OSS).
   - Укажите репозиторий `https://github.com/usagi-dead/usagi-island`.
   - Требование SignPath — сборка должна идти воспроизводимо через GitHub Actions: workflow уже готов в `.github/workflows/release.yml`.
2. **Добавьте 3 секрета в GitHub** (`Settings → Secrets and variables → Actions → New repository secret`):
   - `SIGNPATH_API_TOKEN` — API-токен из кабинета SignPath
   - `SIGNPATH_ORG_ID` — ID вашей организации в SignPath
   - `SIGNPATH_PROJECT_SLUG` — slug проекта (например, `usagi-island`)
3. **Раскомментируйте шаг `Submit to SignPath.io`** в `.github/workflows/release.yml` и поменяйте путь загрузки релиза на `dist-signed/usagi-island.exe`.

После этого каждый новый тег `v*` будет автоматически собираться, официально подписываться сертификатом SignPath и публиковаться в GitHub Releases без предупреждений SmartScreen.
