import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import { ArrowLeft } from "@phosphor-icons/react/dist/csr/ArrowLeft";
import { ArrowsClockwise } from "@phosphor-icons/react/dist/csr/ArrowsClockwise";
import { ArrowUpRight } from "@phosphor-icons/react/dist/csr/ArrowUpRight";
import { BatteryCharging } from "@phosphor-icons/react/dist/csr/BatteryCharging";
import { CheckCircle } from "@phosphor-icons/react/dist/csr/CheckCircle";
import { DownloadSimple } from "@phosphor-icons/react/dist/csr/DownloadSimple";
import { FileArchive } from "@phosphor-icons/react/dist/csr/FileArchive";
import { GithubLogo } from "@phosphor-icons/react/dist/csr/GithubLogo";
import { ImageSquare } from "@phosphor-icons/react/dist/csr/ImageSquare";
import { Lightning } from "@phosphor-icons/react/dist/csr/Lightning";
import { LockKey } from "@phosphor-icons/react/dist/csr/LockKey";
import { Palette } from "@phosphor-icons/react/dist/csr/Palette";
import { Plus } from "@phosphor-icons/react/dist/csr/Plus";
import {
  BRANDS,
  COPY,
  DEFAULT_RELEASE,
  GALLERY_IDS,
  LANGUAGES,
  LATEST_RELEASE_API,
  RELEASES_ALL,
  REPO,
  SHOTS,
  STORAGE_LANG_KEY,
  VALID_SECTIONS,
  detectInitialLang,
} from "./data.js";

const ICONS = {
  Lightning,
  FileArchive,
  BatteryCharging,
  Palette,
  GithubLogo,
  CheckCircle,
  ArrowsClockwise,
  LockKey,
};

/* ---------- routing ---------- */

function parseRoute(rawHash) {
  const hash = (rawHash || "").trim();
  if (!hash || hash === "#") return { page: "home", anchor: "" };
  if (hash === "#/privacy" || hash === "#privacy") return { page: "privacy", anchor: "" };
  if (hash === "#/terms" || hash === "#terms") return { page: "terms", anchor: "" };
  if (hash === "#/") return { page: "home", anchor: "" };
  if (hash.startsWith("#/")) return { page: "404", anchor: "" };
  const anchor = hash.slice(1);
  if (VALID_SECTIONS.includes(anchor)) return { page: "home", anchor };
  return { page: "404", anchor: "" };
}

/* ---------- release & OS helpers ---------- */

function detectVisitorOs() {
  if (typeof navigator === "undefined") return null;
  const platform = String(navigator.userAgentData?.platform || navigator.platform || "").toLowerCase();
  const ua = String(navigator.userAgent || "").toLowerCase();
  if (platform.includes("win")) return "windows";
  if (platform.includes("mac") && !ua.includes("iphone") && !ua.includes("ipad")) return "macos";
  if (platform.includes("linux") && !ua.includes("android")) return "linux";
  if (ua.includes("windows")) return "windows";
  if ((ua.includes("mac os") || ua.includes("macintosh")) && !ua.includes("iphone") && !ua.includes("ipad")) {
    return "macos";
  }
  if (ua.includes("linux") && !ua.includes("android")) return "linux";
  return null;
}

function safeReleaseUrl(raw, fallback) {
  if (typeof raw !== "string") return fallback;
  try {
    const u = new URL(raw);
    const ok =
      u.protocol === "https:" &&
      u.hostname === "github.com" &&
      !u.port &&
      !u.username &&
      !u.password &&
      !u.search &&
      !u.hash &&
      !u.pathname.includes("..") &&
      !u.pathname.includes("%") &&
      /^\/FafuckTuf\/DeviceHUB\/releases\/download\/[^/%]+\/[A-Za-z0-9._-]+\.(?:exe|AppImage|deb|dmg)(?:\.sha256)?$/.test(
        u.pathname,
      );
    return ok ? u.href : fallback;
  } catch {
    return fallback;
  }
}

function formatSizeMb(asset, fallback = "") {
  return typeof asset?.size === "number" && asset.size > 0
    ? `${(asset.size / (1024 * 1024)).toFixed(2)} MB`
    : fallback;
}

function formatShaSize(size) {
  if (typeof size !== "number" || size <= 0) return DEFAULT_RELEASE.shaSizeKb;
  if (size < 1024) return "< 1 KB";
  return `${(size / 1024).toFixed(1)} KB`;
}

function useLatestRelease() {
  const [release, setRelease] = useState(DEFAULT_RELEASE);

  useEffect(() => {
    const controller = new AbortController();

    async function load() {
      try {
        const res = await fetch(LATEST_RELEASE_API, {
          signal: controller.signal,
          headers: { Accept: "application/vnd.github+json" },
        });
        if (!res.ok) return;
        const data = await res.json();
        if (controller.signal.aborted || !data || typeof data !== "object") return;

        const assets = Array.isArray(data.assets) ? data.assets : [];
        const exeAsset = assets.find((asset) => asset?.name === "DeviceHUB.exe");
        const shaAsset = assets.find((asset) => asset?.name === "DeviceHUB.exe.sha256");
        const appImageAsset = assets.find(
          (asset) => typeof asset?.name === "string" && asset.name.toLowerCase().endsWith(".appimage"),
        );
        const debAsset = assets.find(
          (asset) => typeof asset?.name === "string" && asset.name.toLowerCase().endsWith(".deb"),
        );
        const dmgAsset = assets.find(
          (asset) => typeof asset?.name === "string" && asset.name.toLowerCase().endsWith(".dmg"),
        );

        setRelease({
          version: typeof data.tag_name === "string" && data.tag_name.trim()
            ? data.tag_name.trim()
            : DEFAULT_RELEASE.version,
          exeUrl: safeReleaseUrl(exeAsset?.browser_download_url, DEFAULT_RELEASE.exeUrl),
          exeSizeMb: formatSizeMb(exeAsset, DEFAULT_RELEASE.exeSizeMb),
          shaUrl: safeReleaseUrl(shaAsset?.browser_download_url, DEFAULT_RELEASE.shaUrl),
          shaSizeKb: formatShaSize(shaAsset?.size),
          appImageUrl: safeReleaseUrl(appImageAsset?.browser_download_url, RELEASES_ALL),
          appImageSizeMb: formatSizeMb(appImageAsset, ""),
          debUrl: safeReleaseUrl(debAsset?.browser_download_url, RELEASES_ALL),
          debSizeMb: formatSizeMb(debAsset, ""),
          dmgUrl: safeReleaseUrl(dmgAsset?.browser_download_url, RELEASES_ALL),
          dmgSizeMb: formatSizeMb(dmgAsset, ""),
        });
      } catch {
        // Keep fallback release metadata when offline, aborted, or rate-limited.
      }
    }

    load();
    return () => controller.abort();
  }, []);

  return release;
}

/* ---------- hooks ---------- */

function useReveal() {
  const ref = useRef(null);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const io = new IntersectionObserver(
      ([entry]) => {
        if (entry.isIntersecting) {
          el.classList.add("is-in");
          io.disconnect();
        }
      },
      { threshold: 0.12 },
    );
    io.observe(el);
    return () => io.disconnect();
  }, []);
  return ref;
}

function Reveal({ as: Tag = "div", className = "", ...rest }) {
  const ref = useReveal();
  return <Tag ref={ref} className={`reveal ${className}`} {...rest} />;
}

function useActiveSection(ids, enabled) {
  const [active, setActive] = useState("");
  useEffect(() => {
    if (!enabled) {
      setActive("");
      return;
    }
    const io = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) setActive(entry.target.id);
        });
      },
      { rootMargin: "-40% 0px -55% 0px" },
    );
    ids.forEach((id) => {
      const el = document.getElementById(id);
      if (el) io.observe(el);
    });
    return () => io.disconnect();
  }, [ids, enabled]);
  return active;
}

/* ---------- shared pieces ---------- */

function LangSwitcher({ lang, onChange, ariaLabel, className = "" }) {
  return (
    <div className={`lang-switch ${className}`} role="group" aria-label={ariaLabel}>
      {LANGUAGES.map((item) => (
        <button
          key={item.code}
          type="button"
          className={`lang-btn caption-3 ${lang === item.code ? "is-active" : ""}`}
          aria-pressed={lang === item.code}
          aria-label={item.name}
          onClick={() => onChange(item.code)}
        >
          {item.label}
        </button>
      ))}
    </div>
  );
}

function Shot({ id, meta, fallbackPrefix, showCaption = false, className = "" }) {
  const shot = SHOTS[id];
  const [failed, setFailed] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const isHero = id === "hero";

  return (
    <figure className={`shot-wrap ${className}`}>
      <div
        className={`shot ${!loaded && !failed ? "is-loading" : ""}`}
        style={{ aspectRatio: `${shot.w} / ${shot.h}` }}
      >
        {shot.src && !failed ? (
          <img
            src={shot.src}
            alt={`${meta.label}: ${meta.hint}`}
            width={shot.w}
            height={shot.h}
            loading={isHero ? "eager" : "lazy"}
            decoding={isHero ? "sync" : "async"}
            fetchPriority={isHero ? "high" : undefined}
            className={loaded ? "is-loaded" : ""}
            onLoad={() => setLoaded(true)}
            onError={() => setFailed(true)}
          />
        ) : (
          <div className="shot-empty" role="img" aria-label={`${fallbackPrefix}: ${meta.label}`}>
            <ImageSquare size={32} aria-hidden="true" />
            <span className="title-3">{meta.label}</span>
            <span className="caption-2">{meta.hint}</span>
            <code className="caption-5">public/shots/{id}.png</code>
          </div>
        )}
      </div>
      {showCaption && (
        <figcaption className="shot-caption">
          <span className="title-4">{meta.label}</span>
          <span className="caption-2 muted">{meta.hint}</span>
        </figcaption>
      )}
    </figure>
  );
}

function CtaButton({ label, href, download, className = "" }) {
  return (
    <a className={`btn btn-primary button-md ${className}`} href={href} download={download}>
      <DownloadSimple size={20} aria-hidden="true" />
      {label}
    </a>
  );
}

function WindowsIcon() {
  return (
    <svg width="24" height="24" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      <path d="M3 4.5h8.25v6.75H3V4.5Zm9.75 0H21v6.75h-8.25V4.5ZM3 12.75h8.25v6.75H3v-6.75Zm9.75 0H21v6.75h-8.25v-6.75Z" />
    </svg>
  );
}

function AppleIcon() {
  return (
    <svg width="24" height="24" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      <path d="M16.365 12.44c-.022-2.29 1.87-3.39 1.955-3.443-1.066-1.56-2.725-1.774-3.314-1.797-1.41-.144-2.754.832-3.47.832-.717 0-1.825-.812-3-.79-1.544.023-2.967.898-3.762 2.281-1.605 2.785-.41 6.912 1.153 9.172.765 1.106 1.676 2.349 2.874 2.304 1.154-.046 1.59-.746 2.984-.746 1.394 0 1.787.746 3.005.722 1.241-.022 2.027-1.128 2.786-2.238.878-1.284 1.24-2.527 1.261-2.592-.027-.012-2.449-.94-2.472-3.705ZM14.088 5.718c.636-.77 1.064-1.842.947-2.91-.915.037-2.024.61-2.681 1.379-.588.681-1.104 1.773-.966 2.82 1.021.079 2.064-.519 2.7-1.289Z" />
    </svg>
  );
}

function LinuxIcon() {
  return (
    <svg width="24" height="24" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
      <path d="M12 2.5c-2.07 0-3.4 1.66-3.4 3.85 0 .74.08 1.56.18 2.27-.96 1.15-2.08 2.94-2.25 4.89-.09 1.02.18 1.98.65 2.72-.57.42-1.18.96-1.18 1.73 0 .88.88 1.54 2.15 1.54.73 0 1.41-.25 1.92-.66.59.22 1.25.34 1.93.34s1.34-.12 1.93-.34c.51.41 1.19.66 1.92.66 1.27 0 2.15-.66 2.15-1.54 0-.77-.61-1.31-1.18-1.73.47-.74.74-1.7.65-2.72-.17-1.95-1.29-3.74-2.25-4.89.1-.71.18-1.53.18-2.27 0-2.19-1.33-3.85-3.4-3.85Zm-1.2 4.15a.65.65 0 1 1 0 1.3.65.65 0 0 1 0-1.3Zm2.4 0a.65.65 0 1 1 0 1.3.65.65 0 0 1 0-1.3ZM12 8.4c.72 0 1.55.34 1.55.72 0 .38-.83.78-1.55.78s-1.55-.4-1.55-.78c0-.38.83-.72 1.55-.72Zm0 2.4c1.68 0 3.05 1.8 3.05 4.02 0 1.7-.92 2.98-3.05 2.98s-3.05-1.28-3.05-2.98c0-2.22 1.37-4.02 3.05-4.02Z" />
    </svg>
  );
}

/* ---------- navigation ---------- */

function Nav({ t, lang, onLangChange, active, isHome }) {
  const [open, setOpen] = useState(false);

  useEffect(() => {
    document.body.style.overflow = open ? "hidden" : "";
    return () => {
      document.body.style.overflow = "";
    };
  }, [open]);

  useEffect(() => {
    if (!open) return undefined;
    const onKey = (e) => {
      if (e.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open]);

  const close = () => setOpen(false);

  return (
    <header className="nav-wrap">
      <nav className="nav" aria-label={t.navLabel}>
        <a className="nav-logo title-4" href="#top" onClick={close}>
          <img src="./favicon.svg" alt="" width="20" height="20" className="nav-mark" aria-hidden="true" />
          <span>DeviceHUB</span>
        </a>

        <ul className="nav-links">
          {t.nav.map((item) => {
            const isCurrent = isHome && active === item.id;
            return (
              <li key={item.id}>
                <a
                  className={`nav-link title-4 ${isCurrent ? "is-active" : ""}`}
                  aria-current={isCurrent ? "location" : undefined}
                  href={`#${item.id}`}
                >
                  {item.label}
                </a>
              </li>
            );
          })}
        </ul>

        <div className="nav-right">
          <LangSwitcher
            lang={lang}
            onChange={onLangChange}
            ariaLabel={t.langSwitcherLabel}
            className="nav-lang"
          />
          <a className="btn btn-primary button-sm nav-cta" href="#download">
            {t.navCta}
          </a>
          <button
            type="button"
            className={`nav-toggle ${open ? "is-open" : ""}`}
            aria-label={open ? t.closeMenu : t.openMenu}
            aria-expanded={open}
            aria-controls="mobile-menu"
            onClick={() => setOpen((v) => !v)}
          >
            <span className="toggle-line" aria-hidden="true" />
            <span className="toggle-line" aria-hidden="true" />
          </button>
        </div>
      </nav>

      <div
        id="mobile-menu"
        className={`mobile-menu ${open ? "is-open" : ""}`}
        aria-hidden={!open}
        inert={!open || undefined}
      >
        <ul>
          {[...t.nav, { id: "download", label: t.navCta }].map((item, idx) => (
            <li key={item.id} style={{ "--i": Math.min(idx, 6) }}>
              <a
                className="heading-5 mobile-link"
                href={`#${item.id}`}
                onClick={close}
                tabIndex={open ? 0 : -1}
              >
                {item.label}
              </a>
            </li>
          ))}
        </ul>
        <div className="mobile-lang" style={{ "--i": 6 }}>
          <LangSwitcher lang={lang} onChange={onLangChange} ariaLabel={t.langSwitcherLabel} />
        </div>
      </div>
    </header>
  );
}

/* ---------- home sections ---------- */

function Hero({ t, release }) {
  return (
    <section className="hero container" id="top">
      <h1 className="heading-1 hero-title">
        {t.hero.titleLines.map((line, i) => (
          <Fragment key={line}>
            {line}
            {i < t.hero.titleLines.length - 1 && <br />}
          </Fragment>
        ))}
      </h1>
      <p className="body-3 hero-sub">{t.hero.sub}</p>
      <div className="hero-actions">
        <CtaButton label={t.ctaPrimary} href={release.exeUrl} download="DeviceHUB.exe" />
      </div>
      <p className="caption-2 muted hero-proof">{t.hero.proof}</p>
      <Shot
        id="hero"
        meta={t.screens.labels.hero}
        fallbackPrefix={t.screens.fallbackPrefix}
        className="hero-shot"
      />
    </section>
  );
}

function Brands({ t }) {
  return (
    <section className="brands container" id="devices" aria-labelledby="brands-h">
      <h2 id="brands-h" className="title-4 muted brands-title">
        {t.brandsTitle}
      </h2>
      <ul className="brand-list">
        {BRANDS.map((brand) => (
          <li key={brand} className="caption-1">
            {brand}
          </li>
        ))}
      </ul>
      <dl className="stats">
        {t.stats.map((stat) => (
          <div key={stat.label} className="stat">
            <dt className="heading-4">{stat.value}</dt>
            <dd className="caption-2 muted">{stat.label}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

function Problem({ t }) {
  return (
    <Reveal as="section" className="section container split" aria-labelledby="problem-h">
      <div>
        <h2 id="problem-h" className="heading-3 balance">
          {t.problem.title}
        </h2>
        <p className="body-3 muted pretty">{t.problem.body}</p>
      </div>
      <ul className="problem-list">
        {t.problem.items.map((item) => (
          <li key={item} className="body-3 pretty">
            {item}
          </li>
        ))}
      </ul>
    </Reveal>
  );
}

function Benefits({ t }) {
  return (
    <section className="section container" id="features" aria-labelledby="benefits-h">
      <Reveal>
        <h2 id="benefits-h" className="heading-3 balance section-title">
          {t.benefits.title}
        </h2>
      </Reveal>
      <ul className="grid-3">
        {t.benefits.items.map((item) => {
          const Icon = ICONS[item.icon];
          return (
            <Reveal as="li" key={item.title} className="card">
              <Icon size={28} aria-hidden="true" />
              <h3 className="title-2">{item.title}</h3>
              <p className="body-6 muted pretty">{item.body}</p>
            </Reveal>
          );
        })}
      </ul>
    </section>
  );
}

function Tagline({ text }) {
  const words = useMemo(() => text.split(" "), [text]);
  const refs = useRef([]);

  useEffect(() => {
    refs.current = refs.current.slice(0, words.length);
    const io = new IntersectionObserver(
      (entries) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) {
            entry.target.classList.add("is-lit");
            io.unobserve(entry.target);
          }
        });
      },
      { rootMargin: "0px 0px -30% 0px" },
    );
    refs.current.forEach((el) => {
      if (el) {
        el.classList.remove("is-lit");
        io.observe(el);
      }
    });
    return () => io.disconnect();
  }, [words]);

  return (
    <section className="tagline container" aria-label="Tagline">
      <p className="heading-3 tagline-text" aria-label={text}>
        {words.map((word, i) => (
          <span
            key={`${i}-${word}`}
            aria-hidden="true"
            className="word"
            ref={(el) => {
              refs.current[i] = el;
            }}
          >
            {word}{" "}
          </span>
        ))}
      </p>
    </section>
  );
}

function How({ t }) {
  return (
    <section className="section container" id="how" aria-labelledby="how-h">
      <Reveal>
        <h2 id="how-h" className="heading-3 balance section-title">
          {t.how.title}
        </h2>
      </Reveal>
      <ol className="grid-3 steps">
        {t.how.steps.map((step, i) => (
          <Reveal as="li" key={step.title} className="card">
            <span className="step-n caption-3">{i + 1}</span>
            <h3 className="title-2">{step.title}</h3>
            <p className="body-6 muted pretty">{step.body}</p>
          </Reveal>
        ))}
      </ol>
      <Reveal className="features">
        {t.how.features.map((feat) => (
          <div key={feat.title} className="feature">
            <h3 className="title-3">{feat.title}</h3>
            <p className="body-6 muted pretty">{feat.body}</p>
          </div>
        ))}
      </Reveal>
    </section>
  );
}

function Screens({ t }) {
  return (
    <section className="section container" id="screens" aria-labelledby="screens-h">
      <Reveal>
        <h2 id="screens-h" className="heading-3 balance section-title">
          {t.screens.title}
        </h2>
      </Reveal>
      <div className="shots">
        {GALLERY_IDS.map((id) => (
          <Reveal key={id}>
            <Shot
              id={id}
              meta={t.screens.labels[id]}
              fallbackPrefix={t.screens.fallbackPrefix}
              showCaption
            />
          </Reveal>
        ))}
      </div>
    </section>
  );
}

function Proof({ t }) {
  return (
    <section className="section container" id="proof" aria-labelledby="proof-h">
      <Reveal className="split">
        <div>
          <h2 id="proof-h" className="heading-4 balance">
            {t.proof.title}
          </h2>
          <p className="body-3 muted pretty">{t.proof.body}</p>
          <a className="btn btn-secondary button-md" href={REPO}>
            <GithubLogo size={20} aria-hidden="true" />
            {t.proof.cta}
            <ArrowUpRight size={16} aria-hidden="true" />
          </a>
        </div>
        <dl className="specs">
          {t.proof.specs.map(([key, value]) => (
            <div key={key} className="spec">
              <dt className="body-5 muted">{key}</dt>
              <dd className="body-5 spec-val">{value}</dd>
            </div>
          ))}
        </dl>
      </Reveal>

      <ul className="proof-grid">
        {t.proof.cards.map((card) => {
          const Icon = ICONS[card.icon];
          return (
            <Reveal as="li" key={card.title} className="card">
              <Icon size={24} aria-hidden="true" />
              <h3 className="title-2">{card.title}</h3>
              <p className="body-6 muted pretty">{card.body}</p>
            </Reveal>
          );
        })}
      </ul>
    </section>
  );
}

function Faq({ t }) {
  const [open, setOpen] = useState(0);
  return (
    <section className="section container faq" id="faq" aria-labelledby="faq-h">
      <Reveal>
        <h2 id="faq-h" className="heading-3 balance section-title">
          {t.faq.title}
        </h2>
      </Reveal>
      <div className="faq-list">
        {t.faq.items.map((item, i) => {
          const isOpen = open === i;
          return (
            <div key={item.q} className="faq-item">
              <h3>
                <button
                  type="button"
                  className="faq-q title-3"
                  aria-expanded={isOpen}
                  aria-controls={`faq-${i}`}
                  id={`faq-b-${i}`}
                  onClick={() => setOpen(isOpen ? -1 : i)}
                >
                  <span>{item.q}</span>
                  <Plus className="faq-icon" size={20} aria-hidden="true" />
                </button>
              </h3>
              <div id={`faq-${i}`} role="region" aria-labelledby={`faq-b-${i}`} className="faq-a" hidden={!isOpen}>
                <p className="body-6 muted pretty">{item.a}</p>
              </div>
            </div>
          );
        })}
      </div>
    </section>
  );
}

function DownloadSection({ t, release, visitorOs }) {
  const dl = t.download;
  const isWin = visitorOs === "windows";
  const isMac = visitorOs === "macos";
  const isLinux = visitorOs === "linux";

  return (
    <section className="section container dl-section" id="download" aria-labelledby="download-h">
      <Reveal className="dl-header">
        <h2 id="download-h" className="heading-3 balance">
          {dl.title}
        </h2>
        <p className="body-3 muted pretty dl-sub">{dl.sub}</p>
      </Reveal>

      <div className="dl-grid">
        <Reveal as="article" className={`card dl-card ${isWin ? "is-current" : ""}`}>
          <div className="dl-card-top">
            <span className="dl-os-icon">
              <WindowsIcon />
            </span>
            {isWin && <span className="caption-3 dl-badge is-system">{dl.yourSystem}</span>}
          </div>
          <div className="dl-card-head">
            <h3 className="heading-5">{dl.windows.name}</h3>
            <p className="body-6 muted">{dl.windows.sub}</p>
          </div>
          <div className="dl-rows">
            <a className="dl-row" href={release.exeUrl} download="DeviceHUB.exe">
              <span className="dl-row-text">
                <span className="title-4 dl-row-label">{dl.windows.exeLabel}</span>
                <span className="caption-2 muted dl-row-meta">{release.exeSizeMb}</span>
              </span>
              <DownloadSimple size={18} aria-hidden="true" className="dl-row-icon" />
            </a>
            <a
              className="dl-row"
              href={release.shaUrl}
              download="DeviceHUB.exe.sha256"
              title={release.shaSizeKb}
            >
              <span className="dl-row-text">
                <span className="title-4 dl-row-label">{dl.windows.shaLabel}</span>
                <span className="caption-2 muted dl-row-meta">{dl.windows.shaMeta}</span>
              </span>
              <DownloadSimple size={18} aria-hidden="true" className="dl-row-icon" />
            </a>
          </div>
        </Reveal>

        <Reveal as="article" className={`card dl-card ${isMac ? "is-current" : ""}`}>
          <div className="dl-card-top">
            <span className="dl-os-icon">
              <AppleIcon />
            </span>
            <div className="dl-badges">
              {isMac && <span className="caption-3 dl-badge is-system">{dl.yourSystem}</span>}
              {dl.macos.badge && <span className="caption-3 dl-badge">{dl.macos.badge}</span>}
            </div>
          </div>
          <div className="dl-card-head">
            <h3 className="heading-5">{dl.macos.name}</h3>
            {dl.macos.sub && <p className="body-6 muted">{dl.macos.sub}</p>}
          </div>
          <div className="dl-rows">
            {(dl.macos.rows || []).map((row) => {
              const href = release.dmgUrl || row.href || RELEASES_ALL;
              const isDirect = href !== RELEASES_ALL;
              return (
                <a key={row.label} className="dl-row" href={href} download={isDirect || undefined}>
                  <span className="dl-row-text">
                    <span className="title-4 dl-row-label">{row.label}</span>
                    <span className="caption-2 muted dl-row-meta">{release.dmgSizeMb || row.status}</span>
                  </span>
                  {isDirect
                    ? <DownloadSimple size={18} aria-hidden="true" className="dl-row-icon" />
                    : <ArrowUpRight size={16} aria-hidden="true" className="dl-row-icon" />}
                </a>
              );
            })}
          </div>
          {dl.macos.note && <p className="caption-2 muted pretty dl-note">{dl.macos.note}</p>}
        </Reveal>

        <Reveal as="article" className={`card dl-card ${isLinux ? "is-current" : ""}`}>
          <div className="dl-card-top">
            <span className="dl-os-icon">
              <LinuxIcon />
            </span>
            <div className="dl-badges">
              {isLinux && <span className="caption-3 dl-badge is-system">{dl.yourSystem}</span>}
              {dl.linux.badge && <span className="caption-3 dl-badge">{dl.linux.badge}</span>}
            </div>
          </div>
          <div className="dl-card-head">
            <h3 className="heading-5">{dl.linux.name}</h3>
            <p className="body-6 muted">{dl.linux.sub}</p>
          </div>
          <div className="dl-rows">
            {dl.linux.rows.map((row) => {
              const isDeb = row.meta === ".deb";
              const href = (isDeb ? release.debUrl : release.appImageUrl) || row.href || RELEASES_ALL;
              const size = isDeb ? release.debSizeMb : release.appImageSizeMb;
              const isDirect = href !== RELEASES_ALL;
              return (
                <a key={row.label} className="dl-row" href={href} download={isDirect || undefined}>
                  <span className="dl-row-text">
                    <span className="title-4 dl-row-label">{row.label}</span>
                    <span className="caption-2 muted dl-row-meta">{size || row.status}</span>
                  </span>
                  {isDirect
                    ? <DownloadSimple size={18} aria-hidden="true" className="dl-row-icon" />
                    : <ArrowUpRight size={16} aria-hidden="true" className="dl-row-icon" />}
                </a>
              );
            })}
          </div>
          {dl.linux.note && <p className="caption-2 muted pretty dl-note">{dl.linux.note}</p>}
        </Reveal>
      </div>

      <Reveal className="dl-footer">
        <p className="caption-5 muted dl-version">{release.version}</p>
        <a className="caption-1 dl-all-link" href={RELEASES_ALL}>
          <span>{dl.allReleases}</span>
          <ArrowUpRight size={14} aria-hidden="true" />
        </a>
      </Reveal>
    </section>
  );
}

/* ---------- secondary pages (privacy, terms, 404) ---------- */

function LegalPage({ doc, backLabel }) {
  return (
    <article className="section container subpage">
      <a className="btn btn-secondary button-sm subpage-back" href="#top">
        <ArrowLeft size={16} aria-hidden="true" />
        {backLabel}
      </a>
      <header className="subpage-header">
        <h1 className="heading-2 balance">{doc.title}</h1>
        <p className="caption-2 muted">{doc.updated}</p>
        <p className="body-3 muted pretty subpage-intro">{doc.intro}</p>
      </header>
      <div className="subpage-sections">
        {doc.sections.map((section) => (
          <section key={section.heading} className="card">
            <h2 className="title-2">{section.heading}</h2>
            <p className="body-6 muted pretty">{section.body}</p>
          </section>
        ))}
      </div>
    </article>
  );
}

function NotFoundPage({ doc, backLabel }) {
  return (
    <section className="section container not-found" aria-labelledby="nf-title">
      <img src="./favicon.svg" alt="" width="48" height="48" className="nf-mark" aria-hidden="true" />
      <p className="caption-3 muted nf-code">{doc.code}</p>
      <h1 id="nf-title" className="heading-2 balance">
        {doc.title}
      </h1>
      <p className="body-3 muted pretty nf-body">{doc.body}</p>
      <a className="btn btn-primary button-md" href="#top">
        <ArrowLeft size={18} aria-hidden="true" />
        {backLabel}
      </a>
    </section>
  );
}

function Footer({ t, page, version }) {
  return (
    <footer className="footer container">
      <p className="caption-2 muted">{t.footer.version.replace(/v[\d.]+/, version)}</p>
      <ul className="footer-links">
        <li>
          <a className="caption-1" href={REPO}>
            {t.footer.github}
          </a>
        </li>
        <li>
          <a className="caption-1" href={`${REPO}/blob/main/CHANGELOG.md`}>
            {t.footer.changelog}
          </a>
        </li>
        <li>
          <a className="caption-1" href={`${REPO}/blob/main/SECURITY.md`}>
            {t.footer.security}
          </a>
        </li>
        <li>
          <a className="caption-1" href={`${REPO}/blob/main/LICENSE`}>
            {t.footer.license}
          </a>
        </li>
        <li>
          <a
            className={`caption-1 ${page === "privacy" ? "is-current" : ""}`}
            aria-current={page === "privacy" ? "page" : undefined}
            href="#/privacy"
          >
            {t.footer.privacy}
          </a>
        </li>
        <li>
          <a
            className={`caption-1 ${page === "terms" ? "is-current" : ""}`}
            aria-current={page === "terms" ? "page" : undefined}
            href="#/terms"
          >
            {t.footer.terms}
          </a>
        </li>
      </ul>
    </footer>
  );
}

/* ---------- app root ---------- */

export default function App() {
  const [lang, setLang] = useState(detectInitialLang);
  const [route, setRoute] = useState(() => parseRoute(typeof window !== "undefined" ? window.location.hash : ""));
  const release = useLatestRelease();
  const visitorOs = useMemo(() => detectVisitorOs(), []);
  const t = Object.hasOwn(COPY, lang) ? COPY[lang] : COPY.en;

  const sectionIds = useMemo(() => t.nav.map((item) => item.id), [t]);
  const active = useActiveSection(sectionIds, route.page === "home");

  useEffect(() => {
    document.documentElement.lang = lang;
    document.title = t.metaTitle;
    try {
      window.localStorage.setItem(STORAGE_LANG_KEY, lang);
    } catch {
      // Ignore storage access errors in restricted contexts.
    }
  }, [lang, t.metaTitle]);

  useEffect(() => {
    const onHash = () => {
      const next = parseRoute(window.location.hash);
      setRoute(next);
      if (next.page !== "home" || !next.anchor || next.anchor === "top") {
        window.scrollTo({ top: 0, behavior: "auto" });
      }
    };
    window.addEventListener("hashchange", onHash);
    return () => window.removeEventListener("hashchange", onHash);
  }, []);

  // Ensure direct anchor links scroll to the target when returning from a subpage.
  useEffect(() => {
    if (route.page === "home" && route.anchor && route.anchor !== "top") {
      const el = document.getElementById(route.anchor);
      if (el) el.scrollIntoView({ behavior: "auto" });
    }
  }, [route]);

  return (
    <>
      <a className="skip title-4" href="#main">
        {t.skipToContent}
      </a>
      <Nav t={t} lang={lang} onLangChange={setLang} active={active} isHome={route.page === "home"} />
      <main id="main">
        {route.page === "privacy" && <LegalPage doc={t.privacy} backLabel={t.backHome} />}
        {route.page === "terms" && <LegalPage doc={t.terms} backLabel={t.backHome} />}
        {route.page === "404" && <NotFoundPage doc={t.notFound} backLabel={t.backHome} />}
        {route.page === "home" && (
          <>
            <Hero t={t} release={release} />
            <Brands t={t} />
            <Problem t={t} />
            <Benefits t={t} />
            <Tagline text={t.tagline} />
            <How t={t} />
            <Screens t={t} />
            <Proof t={t} />
            <Faq t={t} />
            <DownloadSection t={t} release={release} visitorOs={visitorOs} />
          </>
        )}
      </main>
      <Footer t={t} page={route.page} version={release.version} />
    </>
  );
}
