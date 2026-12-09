// tau: lets the tauOS shell search and control Spotify.
//
// Connects to tau-bridge-spotify over a WebSocket on 127.0.0.1 and proves itself with the
// token in tau-token.js, which the bridge writes. Then it tells the bridge what plays and
// answers its requests:
//   bridge -> here  { id, cmd: "search", query } | { id, cmd: "play", uri, queue }
//                   | { id, cmd: "control", action }
//   here -> bridge  { id, ok: true, data } | { id, ok: false, error }
//                   { event: "playback", playback }
//
// Searching uses the client's own search, so no Spotify developer app is needed. Spotify
// renames its internals now and then; the search tries several names and falls back to
// the Web API with the client's own login.

(async function tau() {
    const PORT = 48931;
    const RETRY_MS = 3000;
    const LIMIT = 6;

    while (!globalThis.Spicetify?.Player?.data && !globalThis.Spicetify?.Player?.addEventListener) {
        await new Promise(resolve => setTimeout(resolve, 300));
    }
    while (!Spicetify.Platform || !Spicetify.CosmosAsync) {
        await new Promise(resolve => setTimeout(resolve, 300));
    }

    const log = (...args) => console.log("[tau]", ...args);

    for (let tries = 0; !globalThis.TAU_TOKEN; tries++) {
        if (tries === 20) log("no token yet: is tau-bridge-spotify running?");
        await new Promise(resolve => setTimeout(resolve, 500));
    }

    function item(kind, uri, title, subtitle, image, length) {
        return { kind, uri, title: title ?? "", subtitle: subtitle ?? "", image: image ?? "", length: length ?? 0 };
    }

    // The client names pictures as spotify: links; the shell wants a web address
    function imageUrl(url) {
        if (!url) return "";
        if (url.startsWith("spotify:image:")) return "https://i.scdn.co/image/" + url.slice("spotify:image:".length);
        if (url.startsWith("spotify:mosaic:")) return "https://mosaic.scdn.co/300/" + url.slice("spotify:mosaic:".length).split(":").join("");
        return url;
    }

    function pickImage(sources) {
        const list = (sources ?? []).filter(s => s?.url);
        if (list.length === 0) return "";
        const fitting = list.filter(s => !s.width || s.width >= 64).sort((a, b) => (a.width ?? 0) - (b.width ?? 0));
        return imageUrl((fitting[0] ?? list[0]).url);
    }

    function names(artists) {
        return (artists ?? []).map(a => a?.profile?.name ?? a?.name).filter(Boolean).join(", ");
    }

    function fromEntity(kind, t) {
        if (!t?.uri) return null;
        switch (kind) {
        case "track":
            return item("track", t.uri, t.name, `${names(t.artists?.items)} · ${t.albumOfTrack?.name ?? ""}`,
                pickImage(t.albumOfTrack?.coverArt?.sources), Math.round((t.duration?.totalMilliseconds ?? 0) / 1000));
        case "artist":
            return item("artist", t.uri, t.profile?.name ?? t.name, "artist", pickImage(t.visuals?.avatarImage?.sources));
        case "album":
            return item("album", t.uri, t.name, `album · ${names(t.artists?.items)}`, pickImage(t.coverArt?.sources));
        case "playlist":
            return item("playlist", t.uri, t.name, `playlist · ${t.ownerV2?.data?.name ?? t.owner?.name ?? ""}`,
                pickImage(t.images?.items?.[0]?.sources));
        default:
            return null;
        }
    }

    // The internal search answers in a shape that moves around, so it is read loosely
    function fromGraphQL(data) {
        const s = data?.data?.searchV2 ?? data?.searchV2 ?? {};
        const out = [];
        for (const wrapper of s.topResultsV2?.itemsV2 ?? s.topResults?.itemsV2 ?? s.topResults?.items ?? []) {
            const inner = wrapper?.item ?? wrapper;
            const t = inner?.data ?? inner;
            const typename = String(t?.__typename ?? inner?.__typename ?? t?.uri?.split(":")[1] ?? "").toLowerCase();
            const kind = ["track", "artist", "album", "playlist"].find(k => typename.includes(k)) ?? "";
            const entry = fromEntity(kind, t);
            if (entry) out.push(entry);
        }
        for (const wrapper of s.tracksV2?.items ?? s.tracks?.items ?? []) {
            const entry = fromEntity("track", wrapper?.item?.data ?? wrapper?.data ?? wrapper);
            if (entry) out.push(entry);
        }
        for (const wrapper of s.artists?.items ?? []) {
            const entry = fromEntity("artist", wrapper?.data ?? wrapper);
            if (entry) out.push(entry);
        }
        for (const wrapper of s.albumsV2?.items ?? s.albums?.items ?? []) {
            const entry = fromEntity("album", wrapper?.data ?? wrapper);
            if (entry) out.push(entry);
        }
        for (const wrapper of s.playlists?.items ?? []) {
            const entry = fromEntity("playlist", wrapper?.data ?? wrapper);
            if (entry) out.push(entry);
        }
        return out;
    }

    function fromWebApi(r) {
        const out = [];
        for (const t of r?.tracks?.items ?? [])
            if (t) out.push(item("track", t.uri, t.name, `${names(t.artists)} · ${t.album?.name ?? ""}`, pickImage(t.album?.images), Math.round(t.duration_ms / 1000)));
        for (const a of r?.artists?.items ?? [])
            if (a) out.push(item("artist", a.uri, a.name, "artist", pickImage(a.images)));
        for (const a of r?.albums?.items ?? [])
            if (a) out.push(item("album", a.uri, a.name, `album · ${names(a.artists)}`, pickImage(a.images)));
        for (const p of r?.playlists?.items ?? [])
            if (p) out.push(item("playlist", p.uri, p.name, `playlist · ${p.owner?.display_name ?? ""}`, pickImage(p.images)));
        return out;
    }

    // The person's own playlists come first, straight from the client
    async function ownPlaylists(query) {
        try {
            const root = await Spicetify.Platform.RootlistAPI.getContents();
            const flat = [];
            (function walk(items) {
                for (const i of items ?? []) {
                    if (i.type === "folder") walk(i.items);
                    else if (i.type === "playlist") flat.push(i);
                }
            })(root?.items);
            const q = query.toLowerCase();
            return flat.filter(p => (p.name ?? "").toLowerCase().includes(q)).slice(0, 3)
                .map(p => item("playlist", p.uri, p.name, "your playlist", pickImage(p.images)));
        } catch (e) {
            log("library", e);
            return [];
        }
    }

    function unique(items) {
        const seen = new Set();
        return items.filter(i => !seen.has(i.uri) && seen.add(i.uri));
    }

    async function search(query) {
        const own = await ownPlaylists(query);
        const defs = Spicetify.GraphQL?.Definitions ?? {};
        const variables = {
            searchTerm: query, offset: 0, limit: LIMIT, numberOfTopResults: LIMIT * 2,
            includeAudiobooks: true, includeArtistHasConcertsField: false, includePreReleases: true,
            includeAuthors: false, includeMusicVideos: false, includeNotMusic: false
        };
        for (const name of ["searchModalResults", "searchDesktop"]) {
            if (!defs[name]) continue;
            try {
                const found = fromGraphQL(await Spicetify.GraphQL.Request(defs[name], variables));
                if (found.length) return unique(own.concat(found));
            } catch (e) {
                log(name, e);
            }
        }
        const web = await Spicetify.CosmosAsync.get(
            `https://api.spotify.com/v1/search?q=${encodeURIComponent(query)}&type=track,artist,album,playlist&limit=${LIMIT}`);
        if (web?.error) throw new Error(web.error.message ?? `web api ${web.error.status}`);
        return unique(own.concat(fromWebApi(web)));
    }

    async function play(uri, queue) {
        if (queue) {
            await Spicetify.addToQueue([{ uri }]);
            return "queued";
        }
        await Spicetify.Player.playUri(uri);
        return "playing";
    }

    function control(action) {
        const P = Spicetify.Player;
        switch (action) {
        case "play-pause": P.togglePlay(); break;
        case "next": P.next(); break;
        case "previous": P.back(); break;
        case "shuffle": P.toggleShuffle(); break;
        case "repeat": P.toggleRepeat(); break;
        case "like": P.toggleHeart(); break;
        default: throw new Error(`unknown action ${action}`);
        }
        setTimeout(sendPlayback, 300);
        return action;
    }

    function playback() {
        const P = Spicetify.Player;
        const meta = P.data?.item?.metadata ?? {};
        const uri = P.data?.item?.uri ?? "";
        const repeat = P.getRepeat?.() ?? 0;
        return {
            playing: P.isPlaying?.() ?? !P.data?.isPaused,
            track: uri ? {
                title: meta.title ?? P.data?.item?.name ?? "",
                artist: meta.artist_name ?? names(P.data?.item?.artists),
                album: meta.album_title ?? P.data?.item?.album?.name ?? "",
                art: imageUrl(meta.image_url ?? ""),
                uri,
                length: Math.round((P.getDuration?.() ?? 0) / 1000)
            } : null,
            shuffle: !!P.getShuffle?.(),
            repeat: repeat === 2 ? "track" : repeat === 1 ? "context" : "off",
            liked: !!P.getHeart?.(),
            client: true
        };
    }

    let socket = null;

    function sendPlayback() {
        if (socket?.readyState === WebSocket.OPEN)
            socket.send(JSON.stringify({ event: "playback", playback: playback() }));
    }

    Spicetify.Player.addEventListener("songchange", () => setTimeout(sendPlayback, 100));
    Spicetify.Player.addEventListener("onplaypause", sendPlayback);

    async function handle(message) {
        let request;
        try {
            request = JSON.parse(message);
        } catch (e) {
            return;
        }
        const reply = (ok, payload) => socket?.send(JSON.stringify(Object.assign({ id: request.id, ok }, payload)));
        try {
            let data;
            if (request.cmd === "search") data = await search(String(request.query ?? ""));
            else if (request.cmd === "play") data = await play(String(request.uri ?? ""), !!request.queue);
            else if (request.cmd === "control") data = control(request.action);
            else throw new Error(`unknown command ${request.cmd}`);
            reply(true, { data });
        } catch (e) {
            reply(false, { error: String(e?.message ?? e) });
        }
    }

    // The bridge may start after Spotify or restart, so this keeps trying quietly
    function connect() {
        try {
            socket = new WebSocket(`ws://127.0.0.1:${PORT}`);
        } catch (e) {
            log("cannot open the socket", e);
            setTimeout(connect, RETRY_MS * 10);
            return;
        }
        socket.onopen = () => {
            log("connected to the tauOS shell");
            socket.send(JSON.stringify({ hello: "tau", version: 1, token: globalThis.TAU_TOKEN }));
            sendPlayback();
        };
        socket.onmessage = event => handle(event.data);
        socket.onclose = () => {
            socket = null;
            setTimeout(connect, RETRY_MS);
        };
    }
    connect();
})();
