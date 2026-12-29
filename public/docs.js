// Index the translated article itself. A direct link always opens the full reference.
document.addEventListener("DOMContentLoaded", () => {
  const sidebar = document.querySelector(".reference-nav");
  const input = document.getElementById("doc-query");
  const index = document.getElementById("doc-index");
  const results = document.getElementById("doc-results");
  const panel = sidebar.querySelector(".search-panel");
  const toggle = sidebar.querySelector(".toc-toggle");
  const compact = matchMedia("(max-width: 950px)");
  const sections = Array.from(index.querySelectorAll("a"), link =>
    ({ link, section: document.getElementById(link.hash.slice(1)) })).filter(item => item.section);

  const normalize = value => value.normalize("NFKC").toLowerCase().trim().replace(/\s+/g, " ");
  function matches(query) {
    const words = query.split(" ");
    const hits = [];
    for (const { link, section } of sections) {
      const topic = link.textContent.trim();
      let entry;
      for (const block of section.children) {
        if (block.matches("h2, h3")) {
          entry = { id: block.id || section.id, title: block.textContent.trim(), topic, text: "" };
          hits.push(entry);
        } else if (block.matches("dl")) {
          // A definition has its own link. Following paragraphs still belong to the heading.
          for (const row of block.children) {
            hits.push({ id: row.id, topic, title: row.querySelector("dt").textContent.trim(),
              text: row.querySelector("dd").textContent });
          }
        } else {
          const source = block.querySelector("pre") || block;
          entry.text += " " + source.textContent;
        }
      }
    }

    for (const hit of hits) {
      const title = normalize(hit.title);
      const body = normalize(hit.text);
      const all = title + " " + body + " " + hit.id.replaceAll("-", " ");
      if (!words.every(word => all.includes(word))) continue;
      if (title === query || hit.id === query) hit.rank = 6;
      else if (title.includes(query)) hit.rank = hit.topic === hit.title ? 5 : 4;
      else if (words.every(word => title.includes(word))) hit.rank = 3;
      else hit.rank = body.includes(query) ? 2 : 1;
    }
    return hits.filter(hit => hit.rank).sort((a, b) => b.rank - a.rank);
  }

  function showContents(open) {
    index.hidden = !open;
    toggle.setAttribute("aria-expanded", String(open && compact.matches));
    if (open) revealCurrent();
  }
  function reset() {
    input.value = "";
    panel.hidden = true;
    results.replaceChildren();
    showContents(!compact.matches);
  }
  function search() {
    const query = normalize(input.value);
    if (!query) return reset();
    const hits = matches(query);
    showContents(false);
    panel.hidden = false;
    panel.scrollTop = 0;
    sidebar.querySelector(".result-heading").hidden = !hits.length;
    sidebar.querySelector(".no-results").hidden = Boolean(hits.length);
    document.getElementById("match-count").textContent = hits.length;
    results.replaceChildren(...hits.map(hit => {
      const link = document.createElement("a");
      link.href = "#" + hit.id;
      link.textContent = hit.title;
      if (hit.topic !== hit.title) {
        const context = document.createElement("small");
        context.textContent = hit.topic;
        link.append(context);
      }
      return link;
    }));
  }

  sidebar.classList.add("ready");
  if (/Mac|iPhone|iPad/.test(navigator.platform)) sidebar.querySelector("kbd").textContent = "⌘ K";
  sidebar.querySelector(".lookup").hidden = false;
  showContents(!compact.matches);
  compact.addEventListener("change", () => {
    if (panel.hidden) showContents(!compact.matches);
  });
  toggle.addEventListener("click", () => {
    const open = index.hidden;
    reset();
    showContents(open);
  });
  input.addEventListener("input", search);
  sidebar.addEventListener("click", event => {
    if (event.target.closest("a")) reset();
  });
  document.addEventListener("pointerdown", event => {
    if (compact.matches && !sidebar.contains(event.target)) reset();
  });
  sidebar.addEventListener("focusout", event => {
    if (compact.matches && event.relatedTarget && !sidebar.contains(event.relatedTarget)) reset();
  });
  document.addEventListener("keydown", event => {
    if (event.isComposing || event.altKey || event.shiftKey) return;
    if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "k") {
      event.preventDefault();
      input.focus();
      input.select();
    }
  });
  sidebar.addEventListener("keydown", event => {
    if (event.isComposing) return;
    if (event.key === "Escape") {
      event.preventDefault();
      const focus = compact.matches && !index.hidden ? toggle : input;
      reset();
      focus.focus();
    } else if (event.target === input && !panel.hidden) {
      const first = results.querySelector("a");
      if (event.key === "Enter") {
        event.preventDefault();
        first?.click();
      } else if (event.key === "ArrowDown") {
        event.preventDefault();
        first?.focus();
      }
    } else if (results.contains(event.target) && ["ArrowDown", "ArrowUp"].includes(event.key)) {
      event.preventDefault();
      if (event.key === "ArrowUp") (event.target.previousElementSibling || input).focus();
      else event.target.nextElementSibling?.focus();
    }
  });

  // A short window can only fit part of the index. Scroll the index, never the article.
  let pending = false;
  function revealCurrent() {
    if (index.hidden || index.contains(document.activeElement)) return;
    const current = index.querySelector("[aria-current]");
    if (!current) return;
    const item = current.getBoundingClientRect();
    const box = index.getBoundingClientRect();
    if (item.bottom > box.bottom) index.scrollTop += item.bottom - box.bottom;
    else if (item.top < box.top) index.scrollTop += item.top - box.top;
  }
  function markSection() {
    pending = false;
    const threshold = compact.matches ? sidebar.getBoundingClientRect().bottom + 42 : 120;
    const bottom = scrollY + innerHeight >= document.documentElement.scrollHeight - 2;
    let active = sections[0];
    for (const item of sections) {
      if (!bottom && item.section.getBoundingClientRect().top > threshold) break;
      active = item;
    }
    if (active.link.hasAttribute("aria-current")) return;
    index.querySelector("[aria-current]")?.removeAttribute("aria-current");
    active.link.setAttribute("aria-current", "location");
    if (!compact.matches) revealCurrent();
  }
  function schedule() {
    if (!pending) requestAnimationFrame(markSection);
    pending = true;
  }
  window.addEventListener("scroll", schedule, { passive: true });
  window.addEventListener("resize", schedule);
  new ResizeObserver(schedule).observe(document.body);
  // A shorter index can hide the active link even when the topic stays the same.
  new ResizeObserver(revealCurrent).observe(index);
  markSection();
});
