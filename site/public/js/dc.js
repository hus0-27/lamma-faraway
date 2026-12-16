/*
 * A small runtime for the Lamma website's pages, which are written as "design component"
 * pages (.dc.html): HTML with {{holes}}, <sc-if>, <sc-for> and <dc-import>, plus a logic
 * class per page. It renders them with Preact (MIT, loaded before this file).
 *
 * Holes are dotted lookups into what the page's renderVals() returns (or a loop's item);
 * attributes whose whole value is one hole get the raw value (a function, a number, a ref).
 */
(function () {
  'use strict';
  const { h, Component, render } = window.preact;
  const HOLE = /\{\{\s*([^}]*?)\s*\}\}/g;
  const ONE = /^\s*\{\{\s*([^}]*?)\s*\}\}\s*$/;

  function literal(path) {
    if (path === 'true') return { v: true };
    if (path === 'false') return { v: false };
    if (path === 'null') return { v: null };
    if (path === 'undefined') return { v: undefined };
    if (/^-?\d+(\.\d+)?$/.test(path)) return { v: Number(path) };
    const q = path.match(/^(['"])(.*)\1$/);
    if (q) return { v: q[2] };
    return null;
  }

  function lookup(scope, path) {
    const lit = literal(path);
    if (lit) return lit.v;
    let value = scope;
    for (const part of path.split('.')) {
      if (value == null) return undefined;
      value = value[part];
    }
    return value;
  }

  function interpolate(text, scope) {
    return text.replace(HOLE, (_, path) => {
      const v = lookup(scope, path);
      return v == null ? '' : String(v);
    });
  }

  // Attribute names as the HTML parser lowercased them, back to what Preact expects.
  const RENAME = { classname: 'class', htmlfor: 'for', 'aria-pressed': 'aria-pressed' };

  function attributes(el, scope, skip) {
    const props = {};
    for (const attr of Array.from(el.attributes)) {
      let name = attr.name;
      if (skip && skip(name)) continue;
      if (name.startsWith('hint-')) continue;
      name = RENAME[name] || name;
      const whole = attr.value.match(ONE);
      let value = whole ? lookup(scope, whole[1]) : attr.value.indexOf('{{') >= 0 ? interpolate(attr.value, scope) : attr.value;
      if (name.startsWith('on') && name.length > 2) {
        // onClick -> onClick (Preact accepts lowercase too); only functions are bound.
        if (typeof value !== 'function') continue;
      }
      if (name === 'ref') {
        if (typeof value !== 'function' && !(value && typeof value === 'object')) continue;
      }
      if (value === false && (name.startsWith('aria-') || name.startsWith('data-'))) value = 'false';
      if (value === undefined || value === null) continue;
      props[name] = value;
    }
    return props;
  }

  const camel = (s) => s.replace(/-([a-z])/g, (_, c) => c.toUpperCase());

  function renderChildren(node, scope, ctx) {
    const out = [];
    for (const child of Array.from(node.childNodes)) {
      const v = renderNode(child, scope, ctx);
      if (Array.isArray(v)) out.push(...v);
      else if (v != null) out.push(v);
    }
    return out;
  }

  function renderNode(node, scope, ctx) {
    if (node.nodeType === 3) {
      const text = node.nodeValue;
      return text.indexOf('{{') >= 0 ? interpolate(text, scope) : text;
    }
    if (node.nodeType !== 1) return null;
    const tag = node.localName;
    if (tag === 'helmet') return null;
    if (tag === 'sc-if') {
      const raw = node.getAttribute('value') || '';
      const m = raw.match(ONE);
      const on = m ? lookup(scope, m[1]) : raw && raw !== 'false';
      return on ? renderChildren(node, scope, ctx) : null;
    }
    if (tag === 'sc-for') {
      const m = (node.getAttribute('list') || '').match(ONE);
      const list = m ? lookup(scope, m[1]) : null;
      const as = node.getAttribute('as') || 'item';
      if (!Array.isArray(list)) return null;
      const out = [];
      list.forEach((item, index) => {
        const inner = Object.create(scope);
        inner[as] = item;
        inner.$index = index;
        out.push(...renderChildren(node, inner, ctx));
      });
      return out;
    }
    if (tag === 'dc-import') {
      const name = node.getAttribute('name');
      const Comp = registry[name];
      if (!Comp) return null;
      const props = {};
      const raw = attributes(node, scope, (n) => n === 'name');
      for (const k of Object.keys(raw)) props[camel(k)] = raw[k];
      return h(Comp, props);
    }
    const props = attributes(node, scope);
    // <template> keeps its children in .content.
    const source = tag === 'template' ? node.content : node;
    return h(node.localName, props, ...renderChildren(source, scope, ctx));
  }

  // --- loading pages and their components ---------------------------------
  const registry = {};
  const loading = {};
  const headDone = new Set();

  function takeHelmet(doc, key) {
    if (headDone.has(key)) return;
    headDone.add(key);
    const helmet = doc.querySelector('x-dc > helmet');
    if (!helmet) return;
    for (const child of Array.from(helmet.children)) {
      document.head.appendChild(document.importNode(child, true));
    }
  }

  function sameProps(a, b) {
    const ka = Object.keys(a), kb = Object.keys(b);
    if (ka.length !== kb.length) return false;
    for (const k of ka) if (a[k] !== b[k] && typeof a[k] !== 'function') return false;
    return true;
  }

  function makeClass(doc, key, isPart, root) {
    root = root || doc.querySelector('x-dc');
    const script = doc.querySelector('script[data-dc-script]');
    const template = root;
    class Base extends Component {
      shouldComponentUpdate(next, nextState) {
        // A part (like a face) only redraws when its own props or state change.
        return !isPart || nextState !== this.state || !sameProps(this.props, next);
      }
      render() {
        const vals = this.renderVals ? this.renderVals() : {};
        const scope = Object.assign({ props: this.props }, vals);
        const kids = renderChildren(template, scope, this);
        return kids.length === 1 ? kids[0] : h(window.preact.Fragment, null, ...kids);
      }
    }
    const code = script ? script.textContent : 'class Component extends DCLogic {}';
    // The page's own logic, run as written (it only defines its class and helpers).
    const Comp = new Function('DCLogic', code + '\n;return Component;')(Base);
    Comp.displayName = key;
    return Comp;
  }

  function importsOf(doc) {
    return Array.from(new Set(Array.from(doc.querySelectorAll('dc-import')).map((n) => n.getAttribute('name')).filter(Boolean)));
  }

  async function load(name) {
    if (registry[name]) return registry[name];
    if (!loading[name]) {
      loading[name] = (async () => {
        const text = await fetch('/c/' + name + '.dc.html').then((r) => r.text());
        const doc = new DOMParser().parseFromString(text, 'text/html');
        await Promise.all(importsOf(doc).map(load));
        takeHelmet(doc, name);
        registry[name] = makeClass(doc, name, true);
        return registry[name];
      })();
    }
    return loading[name];
  }

  async function start() {
    const tpl = document.getElementById('dc-page');
    const doc = tpl ? tpl.content : document;
    const root = doc.querySelector('x-dc');
    if (!root) return;
    await Promise.all(importsOf(doc).map(load));
    takeHelmet(doc, '#page');
    const Page = makeClass(document, 'Page', false, root);
    const pageProps = window.DC_PROPS || {};
    const mount = document.createElement('div');
    mount.id = 'page';
    (tpl || root).parentNode.insertBefore(mount, tpl || root);
    if (!tpl) root.style.display = 'none';
    render(h(Page, pageProps), mount);
    document.documentElement.classList.add('ready');
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', start);
  else start();
})();
