# Deploying open.wenmarpro.com

This is the procedure for putting Wenmar Open on the internet and keeping it up to date. It is written for the person who operates `app.wenmarpro.com`.

## What runs where

- One container, `wenmar-open`, on the same server as `app.wenmarpro.com`.
- The Kamal proxy already on that server terminates TLS and routes `open.wenmarpro.com` to it.
- The container is limited to half a CPU and 256 MB of memory. Its working set is about 70 MB; the rest of the 256 MB fills with file cache, which the kernel reclaims under pressure.
- The image holds the server binary and two data files: the data file (VIN patterns and the catalog) and the shop file (recalls, bulletins and the other datasets) that was built against it. It is the full shop file of a release, not the smaller one people download. There is no volume and no database to back up. Its one secret is the GitHub token of the feedback form, which `.kamal/secrets` fetches from Bitwarden Secrets Manager at deploy time: set `BWS_ACCESS_TOKEN` in the shell that runs `kamal deploy`.

## Before the first deploy

Do these once.

1. **DNS.** Add an `A` record for `open.wenmarpro.com` pointing at the server that hosts `app.wenmarpro.com` (and an `AAAA` record if that server has one). The proxy asks Let's Encrypt for a certificate on the first request, which fails if the name does not resolve yet. Check:

   ```bash
   dig +short app.wenmarpro.com
   dig +short open.wenmarpro.com
   ```

   Both must print the same address.

2. **Cookies.** The product's session cookie must belong to `app.wenmarpro.com` alone, so the public service never receives it. Sign in to the product and look at the cookie in the browser's developer tools, or:

   ```bash
   curl -sI https://app.wenmarpro.com/ | grep -i '^set-cookie'
   ```

   No cookie may have `Domain=wenmarpro.com` or `Domain=.wenmarpro.com`. A cookie with no `Domain` attribute is right.

3. **A data file.** The image is built around `data/build/wenmar-open-<version>.sqlite3`.

   ```bash
   mise run data
   mise run parity
   mise run catalog-parity
   ```

   Or download the file of the `data-YYYY.MM` release that `DATA_VERSION` in `config/deploy.yml` names, checked against its checksum:

   ```bash
   bin/data-pull
   ```

4. **The data version.** Set `builder.args.DATA_VERSION` in `config/deploy.yml` to that version and commit the change.

5. **A shop file.** The image is also built around `data/build/shop/wenmar-open-shop-<version>.sqlite3`, and it must be one that was built against the data file of step 3: the server refuses any other pair.

   ```bash
   bin/shop-pull
   git diff config/deploy.yml
   ```

   `bin/shop-pull` reads `DATA_VERSION` from `config/deploy.yml`, finds the newest `shop-YYYY.MM.DD` release whose manifest names that data version, downloads its full file (`wenmar-open-shop-full-<version>.sqlite3.gz`, the one with bulletins), checks it against the checksum under `full` in the manifest, stores it as `data/build/shop/wenmar-open-shop-<version>.sqlite3`, and writes its version on the `SHOP_VERSION` line. It never takes the release's other file, the offline one, which has no bulletins. Commit that one-line change. If it says no release pairs with the data version, run the "Shop data release" workflow from `main` and try again when it is done.

6. **Tools.** Docker must be running on the machine you deploy from. Kamal is not one of this repository's tools; use the one you use for `wenmar`. The registry in `config/deploy.yml` is the same one `wenmar` uses.

## Try the image first

```bash
docker build --build-arg DATA_VERSION=2026.09 --build-arg SHOP_VERSION=2026.10.12 -t wenmar-open:local .
docker run --rm -p 3999:3000 --cpus 0.5 --memory 256m -e OPEN_CONNECTIONS=2 -e OPEN_VIN_CACHE_ROWS=50000 wenmar-open:local
```

The build ends by opening both files; it fails if either is missing or was built for another schema version, or if the shop file was matched against another data file. In a second terminal:

```bash
curl -s http://localhost:3999/health
curl -s http://localhost:3999/v1/vin/1HGCM82633A004352
curl -s http://localhost:3999/v1/meta
for i in $(seq 1 20); do curl -s -o /dev/null http://localhost:3999/v1/vehicles/2019_honda_civic/recalls; done
curl -s -o /dev/null -w '%{http_code}\n' 'http://localhost:3999/v1/recalls?q=air+bag'
docker stats --no-stream
```

`/v1/meta` lists `recalls_us`, `recalls_ca` and `bulletins` under `datasets`. If `bulletins` is not there, the image was built around an offline file: run `bin/shop-pull` again and rebuild. `docker stats` after those requests is the first measurement. With the values above the process working set is about 70 MB; `docker stats` may show more because it counts active file cache, which the kernel can reclaim. Expect roughly 60–120 MB; the rest of the container's memory is reclaimable page cache, not heap. If `docker stats` shows more than 160 MB, lower `OPEN_VIN_CACHE_ROWS` and, if needed, `OPEN_CONNECTIONS` under `env.clear` in `config/deploy.yml` (and pass the same values to `docker run` above), and write the figure down here.

Stop it with Ctrl-C.

## Deploy

```bash
bin/ship
```

`bin/ship` is the one command. It needs `BWS_ACCESS_TOKEN` in the shell (Kamal's secrets read it from Bitwarden) and Docker running. It:

1. finds the newest shop release whose manifest names a data release that exists, so the two always pair;
2. downloads both files through their release checksums, and writes their versions into `config/deploy.yml`;
3. commits only `config/deploy.yml` (`deploy: data X, shop Y`) and pushes it to `main`;
4. runs the checks Kamal's pre-build hook runs, then `kamal deploy`;
5. waits for `/health` and reads `/v1/meta`, stopping with an error unless the live data and shop versions are the ones it shipped.

It deploys from a clean `main`: it fast-forwards a `main` that is only behind origin, and refuses one with unrelated uncommitted changes, unpushed commits, or a diverged history. If the newest data release has no shop release yet (the weekly workflow takes about half an hour), it says so and ships the newest complete pair instead.

To deploy by hand, start from a clean checkout of `main`. Kamal builds from the working directory, because the data file is not in git, so anything uncommitted there would be built into the image.

```bash
git status --short        # must print nothing
kamal deploy
```

Before it builds anything, Kamal runs `.kamal/hooks/pre-build`, which is `scripts/deploy-check.sh` (also `mise run deploy-check`). It stops the deploy, saying how to fix each, if the working tree is not clean, if git tracks anything under `data/build`, if `data/build` is a symlink (Docker cannot read through one), or if the data file or the shop file `config/deploy.yml` names is missing. `bin/data-pull` fetches the data file and `bin/shop-pull` the shop file.

`data/build` is never committed, and must stay a real directory. If a commit ever tracks a path in it, the next checkout replaces the directory and git deletes the data files in it, because they are ignored. CI fails on such a commit.

The image is built for `amd64`. On an Apple Silicon machine the first build takes a long time.

If Kamal reports that the proxy is not running on the server, something is wrong with the server, not with this service: the proxy is the one `wenmar` already uses. Do not run `kamal setup` without understanding why.

## Check it

```bash
curl -s https://open.wenmarpro.com/health
curl -si https://open.wenmarpro.com/v1/meta
curl -s https://open.wenmarpro.com/v1/vin/1HGCM82633A004352
kamal app logs | tail -20
```

The pages:

```bash
curl -s -o /dev/null -w '%{http_code}\n' https://open.wenmarpro.com/
curl -sI https://open.wenmarpro.com/vin/1HGCM82633A004352 | grep -i -E 'x-robots-tag|cache-control'
curl -s https://open.wenmarpro.com/robots.txt
curl -s https://open.wenmarpro.com/sitemap.xml | head -5
```

The home page answers `200`; the result page carries `x-robots-tag: noindex` and `cache-control: private, max-age=3600`; `robots.txt` names `https://open.wenmarpro.com/sitemap.xml`; and the sitemap's addresses start with `https://open.wenmarpro.com/`. If they start with anything else, `OPEN_BASE_URL` is wrong in `config/deploy.yml`.

Recalls:

```bash
curl -s https://open.wenmarpro.com/v1/meta
curl -s https://open.wenmarpro.com/v1/vehicles/2019_honda_civic/recalls | head -c 400
curl -s -o /dev/null -w '%{http_code}\n' https://open.wenmarpro.com/v1/recalls/nhtsa/19V888000
curl -s -o /dev/null -w '%{http_code}\n' https://open.wenmarpro.com/v1/vin/1HGCM82633A004352/recalls
curl -s -o /dev/null -w '%{http_code}\n' https://open.wenmarpro.com/recalls
curl -s https://open.wenmarpro.com/makes/honda/civic/2019/recalls | grep -c 'may apply'
curl -s https://open.wenmarpro.com/recalls/nhtsa/19V888000.md | head -n 5
curl -s https://open.wenmarpro.com/llms.txt | grep -c '/recalls'
```

`/v1/meta` lists `recalls_us` and `recalls_ca` under `datasets`, each with an `as_of` date no more than a few days before the shop file's version. The second answer starts `{"vehicle":{"id":"2019_honda_civic"` and has `"may_apply":true` and a `lookup` with NHTSA's and Transport Canada's addresses. The three status codes are `200`. The model-year page says "may apply" at least once, the campaign's Markdown starts with its heading, and `/llms.txt` names the recall routes (a count of at least 5).

If `/v1/meta` shows `"datasets":{}`, the server has no shop file: `OPEN_SHOP_DATA` is missing from `config/deploy.yml`. If a recall route answers `404` with `dataset_unavailable`, the same.

What crawlers, agents and a shared link are given:

```bash
curl -s https://open.wenmarpro.com/robots.txt | grep -c '^User-agent: '
curl -sI https://open.wenmarpro.com/assets/fonts/dm-sans-latin-wght.woff2 | grep -i -E '^(content-type|cache-control)'
curl -sI https://open.wenmarpro.com/assets/og.png | grep -i '^content-type'
curl -sI https://open.wenmarpro.com/.well-known/api-catalog | grep -i -E '^(link|content-type)'
curl -s https://open.wenmarpro.com/ | grep -c 'application/ld+json'
curl -s https://open.wenmarpro.com/vin/1HGCM82633A004352 | grep -c -E 'application/ld\+json|og:url|rel="canonical"'
```

They print `22`; `font/woff2` and `public, max-age=31536000, immutable`; `image/png`; the catalog's `link` and `application/linkset+json`; `1`; and `0`. The last one is the point: a result page carries no structured data, no canonical address and no address for a shared link.

How heavy the home page is, with everything it loads:

```bash
total=0
for file in / /assets/site.css /assets/site.js /assets/fonts/dm-sans-latin-wght.woff2 \
    /assets/fonts/jetbrains-mono-latin-400.woff2 /assets/favicon.svg; do
  size=$(curl -s -o /dev/null -w '%{size_download}' "https://open.wenmarpro.com$file")
  echo "$size $file"
  total=$((total + size))
done
echo "$total in all"
```

The total is under 150,000 bytes, and the first line, the page itself, under 40,000. A proxy or a CDN that compresses makes both smaller; the service itself does not compress.

Once the site is live, [ai-discovery.md](ai-discovery.md) lists what to do by hand so that search engines and AI assistants can find it: the sitemap, the MCP Registry, the connector directories. Nothing in this repository does any of it.

`/v1/meta` must show the data version you deployed, an `x-data-version` header, and no `set-cookie` header. The service's log lines show `GET /v1/vin/1HGCM82633A` and never the last six characters of a VIN. That holds at any address: every part of a path that the caller chose is cut to 11 characters, so `GET /v1/vehicles/1HGCM82633A004352` is logged as `GET /v1/vehicles/1HGCM82633A`.

**That check covers the service's log, not the proxy's.** `kamal app logs` shows what the service writes. The Kamal proxy in front of it writes a request log of its own, with each request's whole path and query string, the client's address and the user agent. A decode through the API is `GET /v1/vin/` followed by the whole VIN. A decode on the website is `GET /vin?vin=` followed by what was typed, which redirects to `GET /vin/` followed by the whole VIN. So the proxy's log would hold every VIN decoded in any of those three ways, next to who asked. Batch decodes and MCP calls send VINs in the body, which neither log records.

This has not been checked against the running proxy; it rests on how the proxy logs requests. Check it on the server after the first deploy:

```bash
kamal proxy logs | grep -E '/vin[/?]' | tail -5
```

That matches all three addresses: `/v1/vin/{VIN}`, `/vin/{VIN}` and `/vin?vin={VIN}`. Decode one VIN each way first, so there is a line of each kind to look at.

If those lines show all 17 characters, the rule that logs keep only the first 11 characters of a VIN is not met on this server, whatever the service does. The service cannot fix that. Choose one before telling anyone the service is live:

- **Accept it and say what is true.** The about page already does: under "What it keeps" it says the service's own log keeps 11 characters and that the hosting proxy keeps a request log with whole addresses. Reword the rule the same way in the design's operations section, and add how long the proxy's log is kept if you want the page to say so.
- **Keep the proxy's log short.** The proxy logs to its container's output, so Docker's log settings for the `kamal-proxy` container decide how much is kept: `docker inspect kamal-proxy --format '{{.HostConfig.LogConfig}}'` shows them. The proxy is shared with `app.wenmarpro.com`, so a change applies to that product's request log too.
- **Keep whole VINs out of it.** Give this service a proxy whose request log is off or leaves out the path, which means its own server or its own proxy.

Until one is chosen, do not say publicly that a VIN's serial number is never logged. The about page does not say it: its words are in `crates/open-server/src/site/pages.rs`, in `about`. If the lines show no whole VIN, or once whole VINs are kept out of the proxy's log, the sentence there about the hosting proxy can be taken out; change it only after this check, and change the test beside it (`the_about_page_claims_only_what_is_known_to_be_true`) with it.

The about page also does not say that Wenmar Pro decodes VINs through this service. Add that sentence when Wenmar Pro has been switched over to it, and not before.

**Check that the abuse ceiling sees real addresses.** This is the one setting that cannot be tested before the service is behind the real proxy. From your own machine, send 601 requests that each claim a different address:

```bash
for i in $(seq 1 601); do
  curl -s -o /dev/null -w '%{http_code}\n' -H "X-Forwarded-For: 10.0.0.$((i % 250))" \
    https://open.wenmarpro.com/v1/meta
done | sort | uniq -c
kamal app logs | grep 'abuse ceiling' | tail -1
```

Expected: 600 answers of `200` and one of `429`, and a log line `over the abuse ceiling address=` followed by your own public address.

- If every answer is `200`, the forged header is being believed. Set `OPEN_TRUSTED_PROXIES` to `0` in `config/deploy.yml`, deploy, and investigate before going further.
- If the address in the log is a private one such as `172.18.0.3`, the proxy is not passing the client's address on, and every visitor is being counted as one. Add `forward_headers: true` under `proxy:` in `config/deploy.yml`, deploy, and run the check again.

## Look at the pages

Tests check what the pages contain. Only looking checks how they look. Before the first deploy, and after any change to the stylesheet or the templates, run `mise run serve` and go through this list in a browser.

- **Phone width.** At 320 pixels wide, nothing scrolls sideways on `/`, `/vin/1HGCM82633A004352`, `/makes`, `/makes/honda`, `/makes/honda/civic/2019`, `/guides/model-year` and `/docs`. A code block on `/docs` scrolls inside its own box. The header is two rows: the wordmark and "by Wenmar Pro", then the navigation.
- **The wordmark.** "Wenmar" in the text colour and "Open" in red, as one word, in bold DM Sans. "by Wenmar Pro" is small and grey beside it.
- **One red action.** Apart from the wordmark, the only red thing on the home page is the Decode button. A result page, a list of makes and a guide have none. The outline around whatever has keyboard focus is red too; that is the focus ring, and it moves.
- **Type.** Text is in DM Sans, and VINs, codes and code blocks are in JetBrains Mono. In the browser's network panel the only font requests are two files under `/assets/fonts/`, and no request goes to another host. With those two files blocked, every page is still readable in the system's own faces, and the text does not jump when they are unblocked.
- **Without JavaScript.** With scripts turned off, type a VIN and press Enter; pick a year and a make and press the button. Both work. The copy and print buttons are not shown.
- **With JavaScript.** On a result page, Copy puts the whole sheet on the clipboard as text, with the vehicle and the VIN on its first two lines, and "Copied" appears beside the buttons. Print opens the print dialogue.
- **Keyboard only.** Tab from the top of the home page: the first stop is "Skip to content", every link and field shows a clear outline when it has focus, and Enter submits each form.
- **Dark scheme.** Switch the system to dark. Text is readable on every page, fields have a visible edge, a warning on a result page is amber on dark amber, and the reds are the same two as in light.
- **Print.** Print preview of a result page, from the light scheme and again from the dark one, shows black text on white: the wordmark in black, the heading, the VIN, the tables and the data version. No navigation, buttons, links list or Wenmar Pro line.
- **A calculator.** At 320 pixels wide, `/tools/parts-matrix` shows eight rows of three boxes with a figure such as `1000.00` whole in each, the header's six entries are on one row under the wordmark, and only the result table scrolls sideways, inside its own box. In the dark scheme a field that could not be read has an amber edge and an amber message. Print preview shows the rows that hold something and the result, and no examples, button or navigation.
- **The Canadian invoice calculator.** At 320 pixels wide, `/tools/canada-invoice-tax` with Quebec chosen shows the list of provinces and five boxes, one to a row, each as wide as the page's column; the two long tire class labels wrap over two or three lines; the result table has two columns and does not scroll sideways. With a province that is not covered in the address, the amber message is under the list and there is no result. Print preview shows the form, the result and the list of sources, and no button or navigation. The footer says "Rates for <province> as of <date>" and not a data version.
- **The gross profit calculator.** At 320 pixels wide, `/tools/gross-profit` shows six boxes, one to a row, each as wide as the page's column, and only its result table scrolls sideways, inside its own box. Print preview shows the form and the result, and no button or navigation.
- **The labor rate calculator.** At 320 pixels wide, `/tools/labor-rate` shows twelve boxes, one to a row, each as wide as the page's column, and its two result tables wrap inside that column with nothing scrolling sideways. Print preview shows both parts of the form and both results, and no button or navigation.
- **The rules pages.** `/rules/canada` lists thirteen provinces and territories, each marked "checked" with a day or "not yet checked". A page that is not checked, such as `/rules/canada/nu` until it is filled in, shows nine headings with "Not yet checked." under each, no rule, no link to a source, and the "Not legal advice" section; its head has `noindex`. A checked page shows under each heading the rule, the law, the day it was read and a link to each source.
- **The wire gauge calculator.** With no resistances checked, `/tools/wire-gauge` shows one amber line, "Not yet checked", no form and no figure. With them checked, at 320 pixels wide it shows two lists and three boxes, one to a row; the result table has five columns and scrolls sideways inside its own box; and one bold sentence under it names a gauge or says none stays within the drop allowed.
- **The battery calculator.** With no table checked, `/tools/battery-state-of-charge` shows one amber line, "Not yet checked", no form and no figure. With a table checked, at 320 pixels wide it shows two lists and two boxes, one to a row, each as wide as the page's column; the result is one bold sentence under a two-column table; and the whole table is under "Table and sources" with a link to each source.
- **The refrigerant chart.** `/tools/refrigerant-pt` shows a heading for each refrigerant. Under one that is checked there is a table of four columns, which at 320 pixels wide scrolls sideways inside its own box, then the day it was checked and a link to each source. Under one that is not there is one amber line, "Not yet checked", and no figure. Print preview shows the tables and no button or navigation.
- **The tire size calculator.** At 320 pixels wide, `/tools/tire-size` shows two boxes, one to a row, each as wide as the page's column; the first result table has three columns and may scroll sideways inside its own box, and nothing else does. A phone shows its letter keyboard for both boxes. Print preview shows the form and both tables, and no button or navigation.
- **A warning.** `/vin/1HGCM82633A004353` (a wrong check digit) shows the decode with one amber line above the tables, which says what position 9 should be and links to the guide.
- **Recalls.** With a shop file in `data/build/shop/` (`mise run serve` picks up the newest there, which is a full file; it never looks in `data/build/shop/offline/`), `/makes/honda/civic/2019/recalls` at 320 pixels wide shows a table for each country that scrolls sideways inside its own box, the day each country's data was current, and the two official lookups; `/recalls/nhtsa/19V888000` shows the campaign and the vehicles it lists; `/vin/1HGCM82633A004352` has a section "Recalls that may apply". None of them says a recall applies to the vehicle.
- **A long name.** The make and the trim with the longest names wrap inside the page at 320 pixels. Find them with:

  ```bash
  sqlite3 -readonly data/build/wenmar-open-*.sqlite3 \
    "SELECT slug, length(name) FROM catalog_make WHERE light = 1 ORDER BY length(name) DESC LIMIT 3"
  ```

- **A shared link.** `/assets/og.png` is the Wenmar mark and the wordmark on off-white, with one line under them, a row naming what the site holds, and its address.
- **A screen reader,** if one is at hand: the page title is read first, the wordmark is read as "Wenmar Open, home", tables are announced with their captions, the VIN field is announced as "VIN", and "Copied" is spoken after Copy is pressed.

## A new shop file

Recalls change every day, and a new shop file is released every Monday. `bin/ship` does the whole thing: it takes the newest complete pair, commits `config/deploy.yml`, deploys, and verifies the live versions.

To do it by hand, from a clean checkout of `main`:

1. `bin/shop-pull`. It downloads the full file of the newest shop release that pairs with `DATA_VERSION` and writes its version on the `SHOP_VERSION` line of `config/deploy.yml`. If it says the file is already here and the line already names it, there is nothing new to deploy.
2. `git commit -am "deploy: shop data <version>"`, and push. Deploy from a clean checkout.
3. `kamal deploy`.
4. `curl -s https://open.wenmarpro.com/v1/meta` shows the new `as_of` dates under `datasets`.

Skipping a week does no harm: the site says how old its recall data is, on every page and in every answer.

## A new data version

Each month, or when a data release is published. **The data file and the shop file change in the same deploy.** A shop file holds the ids of one data file's catalog, and the server does not start over a pair that disagree; nor does the image build.

`bin/ship` handles this: it will not pair the new data file with an older shop file. It waits for a shop release that names the new data version and, until one exists, ships the newest complete pair and says which data release it skipped. To do it by hand:

1. Put the new data file in `data/build/` (step 3 of "Before the first deploy").
2. `DATA_VERSION` is already set: the release writes the version of the `data-YYYY.MM` release into `config/deploy.yml` and commits it to `main` (see "The monthly release" in `docs/releasing.md`). Change the line by hand only when deploying a data release that no release has cut yet.
3. `bin/shop-pull`, and commit the `SHOP_VERSION` line it writes. The "Shop data release" workflow runs by itself when the data release finishes, and takes about half an hour; until it is done, `bin/shop-pull` says that no release pairs with the new data version. Wait for it. Do not deploy the new data file with the old shop file: the image build stops at `open-server check` with "shop file was matched against data version …".
4. Check `git status` is clean, then `kamal deploy`.
5. `curl -s https://open.wenmarpro.com/v1/meta` shows the new version, and the datasets.

Cached answers carry the old version in their `ETag`, so clients fetch fresh ones on their own. The `ETag` carries the shop file's version too, so a new shop file alone has the same effect.

The same holds for a deploy that changes the server and not the data. The `ETag` of every page and answer, and the address of the stylesheet and the script (`?v=`), carry a build id that is worked out from the templates, the assets and the code when the image is built. A reworded page or a fixed stylesheet therefore reaches visitors who hold the old one without the crate's version number being changed. Building the same source again gives the same id, so a redeploy that changes nothing keeps caches warm.

## If something goes wrong

- **The new container does not become healthy.** Kamal leaves the previous one serving. `kamal app logs` shows why; the usual cause is a data file of the wrong schema version, or a shop file that was matched against another data file, either of which the image build should already have refused.
- **A bad release is live.** `kamal rollback <version>` returns to an earlier image; `kamal app containers` lists the versions on the server.
- **The container is killed for memory.** Set `OPEN_CONNECTIONS: "1"` under `env.clear` in `config/deploy.yml` and deploy. The caches are bounded and small at production settings (roughly 10 MB of pattern rows and 4–6 MB of answers), so a kill points at request concurrency or one large response, not cache growth. If it still happens, set `OPEN_VIN_CACHE_ROWS: "0"`, which saves the rest of the cache.
- **A flood of traffic.** The container's limits protect the product, but the traffic still arrives at the product's address. Put a CDN in front of `open.wenmarpro.com`, or move the service to its own server. Neither needs a code change; with a CDN in front, set `OPEN_TRUSTED_PROXIES` to `2`.

## Settings

| Variable | Default | Meaning |
|---|---|---|
| `OPEN_DATA` | none | Path of the data file. Required. It is read through the operating system's page cache, not memory-mapped, so its pages are reclaimable in a container. |
| `OPEN_SHOP_DATA` | none | Path of the shop file: recalls and the other datasets beside the catalog. Optional. When set, the file must have been built against the data file in `OPEN_DATA`, or the server does not start. |
| `PORT` | `3000` | Port to listen on. |
| `OPEN_BASE_URL` | `https://open.wenmarpro.com` | The public address, used in links. |
| `OPEN_TRUSTED_PROXIES` | `0` | Reverse proxies in front that add to `X-Forwarded-For`. `1` in production. |
| `OPEN_RATE_LIMIT` | `600` | Requests one address may make in a minute. |
| `OPEN_PAGE_LIMIT` | `60` | Web pages one address may load in a minute, within `OPEN_RATE_LIMIT`. The API and MCP are not held to it. |
| `OPEN_CONNECTIONS` | `4` | Connection slots. Each holds two read-only connections to the data file and builds its own catalog index, a few megabytes. Production uses `2`; with two slots, a batch of VINs is decoded on one connection at a time. |
| `OPEN_VIN_CACHE_ROWS` | `200000` | Pattern rows of the data file kept between VIN decodes, shared by every slot. A VIN whose rows are kept decodes with no query. A row takes about 190 bytes. The selection cache follows at a quarter as many answers, so this lowers both. `0` turns the cache off. Production uses `50000`: about 10 MB of rows and 12,500 answers. |
| `OPEN_FEEDBACK_EMAIL` | none | Where "Report an error by email" sends mail. Unset: no email link is shown. |
| `OPEN_GITHUB_REPO` | `wenmar-pro/wenmar-open` | The repository "Report an error on this page" opens an issue in, as `owner/name`. |
| `OPEN_GITHUB_TOKEN` | none | A fine-grained GitHub token with only "Issues: read and write" on `OPEN_GITHUB_REPO`. Set: `/feedback` files issues. Unset: it shows links. A secret: never write it in `config/deploy.yml`. |
| `OPEN_GITHUB_API` | `https://api.github.com` | Where GitHub's API is. Change it only in tests. |
| `RUST_LOG` | `info` | Log level. |

With `OPEN_GITHUB_TOKEN` set the service makes one kind of outbound request: `POST {OPEN_GITHUB_API}/repos/{OPEN_GITHUB_REPO}/issues`. The token is the service's only secret. `config/deploy.yml` lists it under `env: secret:`, and `.kamal/secrets` fetches it from Bitwarden Secrets Manager, where the secret must be named `OPEN_GITHUB_TOKEN`. At most 3 reports a minute are filed from one address, and 20 a minute in all.

## Limits that are not settings

These are fixed in the code. They keep one client, or a few, from using up the container's memory or keeping VIN decodes waiting.

| Limit | Value | Over it |
|---|---|---|
| Address: path and query string | 8 KB | `414` with code `uri_too_long` |
| Request head: request line and all headers | 32 KB | `431` from the HTTP layer, with no JSON body, and the connection is closed |
| Request body | 16 KB | `413` with code `payload_too_large` |
| Requests being answered at once | 512 | `503` with code `unavailable`, at once |
| Web pages among those | 32 | the same `503`, as a page |
| Time to answer a request | 10 seconds | `503` with code `unavailable` |
| Connections open at once | 1,024 | Further connections wait until one closes |
| Time for a connection to send a request head, including the wait between two requests on a connection kept open | 120 seconds | The connection is closed |
| Heavier reads of the data file at once: free-text search, and years narrowed by `term` or by a vehicle type | Half of `OPEN_CONNECTIONS` | They wait their turn; the other connections stay free for VIN decodes and the rest of the catalog |

`/health` is exempt from the request limit and from the abuse ceiling, so the proxy's check is answered while the service is refusing other requests. It is not exempt from the connection limit.

No other address is exempt: the recall routes, the overview routes, the recall pages and `/mcp` count against the same `OPEN_RATE_LIMIT` as a VIN decode. The test `tests/it/limit_routes.rs` walks every route of the OpenAPI description and holds that. Web pages also count against the lower `OPEN_PAGE_LIMIT`. `/feedback` has two further limits on top (see "Settings").

The 120 seconds must stay longer than the time the proxy keeps an idle connection to the service open, so that the proxy closes first. If the proxy's log ever shows `502` for requests the service never logged, compare the two.

Free-text search reaches model years through an index. On the 2026.09 data file, in a release build on a development machine with every core free, a search is answered in 1 to 8 ms, 50 searches sent at once are all answered within 100 ms, and VIN decodes sent during them take 3 ms. Years narrowed by `term` or by a vehicle type still read every model year: 60 to 110 ms. Neither has been measured in the release image under `--cpus 0.5`. Do that before announcing search, against the container from "Try the image first":

```bash
for q in a chevy+1500 ram+1500+2019+big+horn "a+b+c+d+e+f+g+h&scope=all"; do
  curl -s -o /dev/null -w "%{http_code} %{time_total}s $q\n" "http://localhost:3999/v1/vehicles/search?q=$q"
done
```
