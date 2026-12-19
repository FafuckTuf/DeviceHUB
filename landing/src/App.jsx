import { useEffect, useMemo, useRef, useState } from "react";
import {
  Lightning,
  FileArchive,
  BatteryCharging,
  Palette,
  GithubLogo,
  List,
  X,
  Plus,
  DownloadSimple,
  ImageSquare,
  ArrowUpRight,
} from "@phosphor-icons/react";
import {
  NAV, BRANDS, STATS, PROBLEMS, BENEFITS, TAGLINE, STEPS, FEATURES, FAQ, SPECS, SHOTS, REPO, RELEASES,
} from "./data.js";

const ICONS = { Lightning, FileArchive, BatteryCharging, Palette, GithubLogo };

/* ---------- hooks ---------- */

// Reveal once when entering the viewport (IntersectionObserver, no scroll listeners).
function useReveal() {
  const ref = useRef(null);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const io = new IntersectionObserver(
      ([e]) => {
        if (e.isIntersecting) {
          el.classList.add("is-in");
          io.disconnect();
        }
      },
      { threshold: 0.15 },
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

function useActiveSection(ids) {
  const [active, setActive] = useState("");
  useEffect(() => {
    const io = new IntersectionObserver(
      (entries) => entries.forEach((e) => e.isIntersecting && setActive(e.target.id)),
      { rootMargin: "-40% 0px -55% 0px" },
    );
    ids.forEach((id) => {
      const el = document.getElementById(id);
      if (el) io.observe(el);
    });
    return () => io.disconnect();
  }, [ids]);
  return active;
}

/* ---------- pieces ---------- */

// Screenshot slot. Shows the image when `src` is set in data.js, otherwise a labeled placeholder.
function Shot({ id, className = "" }) {
  const s = SHOTS[id];
  return (
    <figure className={`shot ${className}`} style={{ aspectRatio: `${s.w} / ${s.h}` }}>
      {s.src ? (
        <img src={s.src} alt={s.label} width={s.w} height={s.h} loading={id === "hero" ? "eager" : "lazy"} />
      ) : (
        <div className="shot-empty" role="img" aria-label={`Screenshot placeholder: ${s.label}`}>
          <ImageSquare size={32} aria-hidden="true" />
          <span className="title-3">{s.label}</span>
          <span className="caption-2">{s.hint}</span>
          <code className="caption-5">public/shots/{id}.png</code>
        </div>
      )}
    </figure>
  );
}

function CtaButton({ children = "Download for Windows", className = "" }) {
  return (
    <a className={`btn btn-primary button-md ${className}`} href={RELEASES}>
      <DownloadSimple size={20} aria-hidden="true" />
      {children}
    </a>
  );
}

function Nav({ active }) {
  const [open, setOpen] = useState(false);
  useEffect(() => {
    document.body.style.overflow = open ? "hidden" : "";
    return () => { document.body.style.overflow = ""; };
  }, [open]);
  const close = () => setOpen(false);
  return (
    <header className="nav-wrap">
      <nav className="nav" aria-label="Main">
        <a className="nav-logo title-4" href="#top" onClick={close}>DeviceHUB</a>
        <ul className="nav-links">
          {NAV.map((n) => (
            <li key={n.id}>
              <a className={`nav-link title-4 ${active === n.id ? "is-active" : ""}`} aria-current={active === n.id ? "location" : undefined} href={`#${n.id}`}>
                {n.label}
              </a>
            </li>
          ))}
        </ul>
        <a className="btn btn-primary button-sm nav-cta" href={RELEASES}>Download</a>
        <button
          className="nav-toggle"
          aria-label={open ? "Close menu" : "Open menu"}
          aria-expanded={open}
          aria-controls="mobile-menu"
          onClick={() => setOpen((v) => !v)}
        >
          {open ? <X size={24} /> : <List size={24} />}
        </button>
      </nav>
      <div id="mobile-menu" className={`mobile-menu ${open ? "is-open" : ""}`} hidden={!open && undefined}>
        <ul>
          {[...NAV, { id: "download", label: "Download" }].map((n, i) => (
            <li key={n.id} style={{ "--i": Math.min(i, 6) }}>
              <a className="heading-5" href={n.id === "download" ? RELEASES : `#${n.id}`} onClick={close} tabIndex={open ? 0 : -1}>
                {n.label}
              </a>
            </li>
          ))}
        </ul>
      </div>
    </header>
  );
}

function Hero() {
  return (
    <section className="hero container" id="top">
      <h1 className="heading-1 hero-title">
        Control every RGB light<br />
        and mouse setting<br />
        from one 4 MB app
      </h1>
      <p className="body-3 hero-sub">
        DeviceHUB sets keyboard lighting, mouse DPI and headset battery for ASUS TUF, Attack Shark, Logitech, Razer and more. One portable Windows exe, no account.
      </p>
      <div className="hero-actions">
        <CtaButton />
      </div>
      <p className="caption-2 muted hero-proof">
        Open source under GPL 3.0 · 136 tests · {"{{GitHub stars, add after launch}}"}
      </p>
      <Shot id="hero" className="hero-shot" />
    </section>
  );
}

function Brands() {
  return (
    <section className="brands container" id="devices" aria-labelledby="brands-h">
      <h2 id="brands-h" className="title-4 muted brands-title">Works with hardware from</h2>
      <ul className="brand-list">
        {BRANDS.map((b) => <li key={b} className="caption-1">{b}</li>)}
      </ul>
      <dl className="stats">
        {STATS.map((s) => (
          <div key={s.label} className="stat">
            <dt className="heading-4">{s.value}</dt>
            <dd className="caption-2 muted">{s.label}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

function Problem() {
  return (
    <Reveal as="section" className="section container split" aria-labelledby="problem-h">
      <div>
        <h2 id="problem-h" className="heading-3 balance">Five vendor apps for five devices is too many</h2>
        <p className="body-3 muted pretty">DeviceHUB replaces the lighting, DPI and battery parts of those apps with one small native program.</p>
      </div>
      <ul className="problem-list">
        {PROBLEMS.map((p) => <li key={p} className="body-3 pretty">{p}</li>)}
      </ul>
    </Reveal>
  );
}

function Benefits() {
  return (
    <section className="section container" id="features" aria-labelledby="benefits-h">
      <Reveal>
        <h2 id="benefits-h" className="heading-3 balance section-title">Less software, same control</h2>
      </Reveal>
      <ul className="grid-3">
        {BENEFITS.map((b) => {
          const Icon = ICONS[b.icon];
          return (
            <Reveal as="li" key={b.title} className="card">
              <Icon size={28} aria-hidden="true" />
              <h3 className="title-2">{b.title}</h3>
              <p className="body-6 muted pretty">{b.body}</p>
            </Reveal>
          );
        })}
      </ul>
    </section>
  );
}

// Word by word reveal (B11). Each word gets its own observer; reduced motion is handled in CSS.
function Tagline() {
  const words = useMemo(() => TAGLINE.split(" "), []);
  const refs = useRef([]);
  useEffect(() => {
    const io = new IntersectionObserver(
      (entries) => entries.forEach((e) => {
        if (e.isIntersecting) {
          e.target.classList.add("is-lit");
          io.unobserve(e.target);
        }
      }),
      { rootMargin: "0px 0px -35% 0px" },
    );
    refs.current.forEach((el) => el && io.observe(el));
    return () => io.disconnect();
  }, []);
  return (
    <section className="tagline container" aria-label="Tagline">
      <p className="heading-3 tagline-text" aria-label={TAGLINE}>
        {words.map((w, i) => (
          <span key={i} aria-hidden="true" className="word" ref={(el) => (refs.current[i] = el)}>{w} </span>
        ))}
      </p>
    </section>
  );
}

function How() {
  return (
    <section className="section container" id="how" aria-labelledby="how-h">
      <Reveal><h2 id="how-h" className="heading-3 balance section-title">Running in three steps</h2></Reveal>
      <ol className="grid-3 steps">
        {STEPS.map((s, i) => (
          <Reveal as="li" key={s.title} className="card">
            <span className="step-n caption-3">{i + 1}</span>
            <h3 className="title-2">{s.title}</h3>
            <p className="body-6 muted pretty">{s.body}</p>
          </Reveal>
        ))}
      </ol>
      <Reveal className="features">
        {FEATURES.map((f) => (
          <div key={f.title} className="feature">
            <h3 className="title-3">{f.title}</h3>
            <p className="body-6 muted pretty">{f.body}</p>
          </div>
        ))}
      </Reveal>
    </section>
  );
}

function Screens() {
  return (
    <section className="section container" id="screens" aria-labelledby="screens-h">
      <Reveal><h2 id="screens-h" className="heading-3 balance section-title">See it before you run it</h2></Reveal>
      <div className="shots">
        {["keyboard", "mouse", "audio", "devices"].map((id) => (
          <Reveal key={id}><Shot id={id} /></Reveal>
        ))}
        <Reveal><Shot id="tray" /></Reveal>
        <Reveal><Shot id="themes" /></Reveal>
      </div>
    </section>
  );
}

function Proof() {
  return (
    <Reveal as="section" className="section container split" aria-labelledby="proof-h">
      <div>
        <h2 id="proof-h" className="heading-4 balance">Built to be checked</h2>
        <p className="body-3 muted pretty">The repository is public, the specs are measured, and updates are verified before they replace your exe.</p>
        <a className="btn btn-secondary button-md" href={REPO}>
          <GithubLogo size={20} aria-hidden="true" /> View source <ArrowUpRight size={16} aria-hidden="true" />
        </a>
      </div>
      <dl className="specs">
        {SPECS.map(([k, v]) => (
          <div key={k} className="spec">
            <dt className="body-5 muted">{k}</dt>
            <dd className="body-5">{v}</dd>
          </div>
        ))}
      </dl>
      {/* TODO: {{testimonial}} block once real user quotes exist. Do not invent. */}
    </Reveal>
  );
}

function Faq() {
  const [open, setOpen] = useState(0);
  return (
    <section className="section container faq" id="faq" aria-labelledby="faq-h">
      <Reveal><h2 id="faq-h" className="heading-3 balance section-title">Questions people ask first</h2></Reveal>
      <div className="faq-list">
        {FAQ.map((f, i) => {
          const isOpen = open === i;
          return (
            <div key={f.q} className="faq-item">
              <h3>
                <button className="faq-q title-3" aria-expanded={isOpen} aria-controls={`faq-${i}`} id={`faq-b-${i}`} onClick={() => setOpen(isOpen ? -1 : i)}>
                  {f.q}
                  <Plus className="faq-icon" size={20} aria-hidden="true" />
                </button>
              </h3>
              <div id={`faq-${i}`} role="region" aria-labelledby={`faq-b-${i}`} className="faq-a" hidden={!isOpen}>
                <p className="body-6 muted pretty">{f.a}</p>
              </div>
            </div>
          );
        })}
      </div>
      {/* TODO: add FAQPage JSON-LD built from FAQ for AEO */}
    </section>
  );
}

function FinalCta() {
  return (
    <Reveal as="section" className="section container final" id="download" aria-labelledby="final-h">
      <h2 id="final-h" className="heading-3 balance">Try it in under a minute</h2>
      <p className="body-3 muted pretty">Free, open source, and nothing to uninstall. Delete the exe and it is gone.</p>
      <CtaButton />
    </Reveal>
  );
}

function Footer() {
  return (
    <footer className="footer container">
      <p className="caption-2 muted">DeviceHUB v0.8.0 · GPL 3.0 only</p>
      <ul className="footer-links">
        <li><a className="caption-1" href={REPO}>GitHub</a></li>
        <li><a className="caption-1" href={`${REPO}/blob/main/CHANGELOG.md`}>Changelog</a></li>
        <li><a className="caption-1" href={`${REPO}/blob/main/SECURITY.md`}>Security</a></li>
        <li><a className="caption-1" href={`${REPO}/blob/main/LICENSE`}>License</a></li>
        {/* TODO: Privacy policy and Terms pages if the site collects anything. Currently collects nothing. */}
      </ul>
    </footer>
  );
}

export default function App() {
  const ids = useMemo(() => NAV.map((n) => n.id), []);
  const active = useActiveSection(ids);
  return (
    <>
      <a className="skip title-4" href="#main">Skip to content</a>
      <Nav active={active} />
      <main id="main">
        <Hero />
        <Brands />
        <Problem />
        <Benefits />
        <Tagline />
        <How />
        <Screens />
        <Proof />
        <Faq />
        <FinalCta />
      </main>
      <Footer />
    </>
  );
}
