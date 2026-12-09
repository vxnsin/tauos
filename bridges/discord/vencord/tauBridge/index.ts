/*
 * tauBridge: a Vencord user plugin that shows Discord in the tauOS shell.
 *
 * It tells tau-bridge-discord (bridges/discord) about direct messages and mentions, calls
 * that ring and how they ended, your mute and deafen, and who is in your voice channel.
 * It takes the bridge's commands back: the contact list for the launcher, open a DM, call
 * someone, send a message, take or decline a call, mute, deafen, leave the channel.
 * The line protocol is described in bridges/discord/src/lib.rs.
 *
 * Built into Vencord by `tau apps plugin`. Discord's internal names change now and then;
 * when something stops working, check them first.
 */

import definePlugin, { PluginNative } from "@utils/types";
import { sendMessage } from "@utils/discord";
import { findByPropsLazy, findStoreLazy } from "@webpack";
import { ChannelStore, GuildMemberStore, GuildStore, NavigationRouter, ReadStateStore, RelationshipStore, RestAPI, SelectedChannelStore, UserStore } from "@webpack/common";

const Native = VencordNative.pluginHelpers.TauBridge as PluginNative<typeof import("./native")>;

const MediaEngineStore = findStoreLazy("MediaEngineStore");
const VoiceStateStore = findStoreLazy("VoiceStateStore");
const ChannelActions = findByPropsLazy("selectVoiceChannel", "selectChannel");
const AudioActions = findByPropsLazy("toggleSelfMute", "toggleSelfDeaf");
const CallActions = findByPropsLazy("stopRinging", "ring");

let commandPoll: ReturnType<typeof setInterval> | undefined;

// calls the bridge was told about, and the ones declined from the shell
const ringingCalls = new Map<string, { caller: string; avatar: string; group: boolean }>();
const declinedCalls = new Set<string>();
// whose microphone is open right now
const speaking = new Set<string>();

function displayName(user: any): string {
    return user?.globalName ?? user?.username ?? "someone";
}

// PNG rather than Discord's WebP, which the shell reads more surely
function asPng(url: string): string {
    return url.replace(/\.webp(\?|$)/, ".png$1");
}

function avatarOf(user: any): string {
    return asPng(user?.getAvatarURL?.(undefined, 128) ?? "");
}

function groupIcon(channel: any): string {
    if (channel?.icon)
        return `https://cdn.discordapp.com/channel-icons/${channel.id}/${channel.icon}.png?size=128`;
    return avatarOf(UserStore.getUser(channel?.recipients?.[0]));
}

function groupName(channel: any): string {
    if (channel?.name)
        return channel.name;
    const names = (channel?.recipients ?? []).map((id: string) => displayName(UserStore.getUser(id)));
    return names.slice(0, 3).join(", ") + (names.length > 3 ? ` +${names.length - 3}` : "");
}

function focusWindow() {
    try {
        (window as any).VesktopNative?.win?.focus?.();
    } catch {
        // not Vesktop
    }
}

function sendSelf() {
    Native.send({ type: "self", muted: MediaEngineStore.isSelfMute(), deafened: MediaEngineStore.isSelfDeaf() });
}

// Everyone in your voice channel, you first; an empty channelId when you are in none
function voiceState() {
    const channelId = SelectedChannelStore.getVoiceChannelId();
    if (!channelId)
        return { type: "voice", channelId: "" };
    const channel = ChannelStore.getChannel(channelId);
    const guildId = channel?.guild_id ?? null;
    const me = UserStore.getCurrentUser()?.id;
    const states = Object.values<any>(VoiceStateStore.getVoiceStatesForChannel(channelId) ?? {});
    const members = states.map(state => {
        const user = UserStore.getUser(state.userId);
        const you = state.userId === me;
        return {
            userId: state.userId,
            name: (guildId && GuildMemberStore.getNick?.(guildId, state.userId)) || displayName(user),
            avatar: asPng(user?.getAvatarURL?.(guildId ?? undefined, 64) ?? ""),
            you,
            muted: you ? MediaEngineStore.isSelfMute() : !!(state.selfMute || state.mute),
            deafened: you ? MediaEngineStore.isSelfDeaf() : !!(state.selfDeaf || state.deaf),
            speaking: speaking.has(state.userId)
        };
    }).sort((a, b) => a.you !== b.you ? (a.you ? -1 : 1) : a.name.localeCompare(b.name));
    return {
        type: "voice",
        channelId,
        channel: channel?.type === 1 || channel?.type === 3 ? groupName(channel) : channel?.name ?? "call",
        guild: guildId ? GuildStore.getGuild(guildId)?.name ?? "" : "",
        members
    };
}

// several updates come at once when someone joins; one look after them is enough
let voiceTimer: ReturnType<typeof setTimeout> | undefined;
function sendVoice() {
    clearTimeout(voiceTimer);
    voiceTimer = setTimeout(() => Native.send(voiceState()), 80);
}

// Discord used to send the rung users as `ringing`, now as `ongoingRings` keyed by id
function ringingUsers(ringing: string[] | undefined, ongoingRings: Record<string, unknown> | undefined): string[] {
    return ringing ?? Object.keys(ongoingRings ?? {});
}

function handleCall(channelId: string, ringing: string[]) {
    const me = UserStore.getCurrentUser()?.id;
    const ringsMe = !!me && ringing.includes(me);
    if (ringsMe && !ringingCalls.has(channelId)) {
        const channel = ChannelStore.getChannel(channelId);
        const user = UserStore.getUser(channel?.recipients?.[0]);
        const info = channel?.type === 3
            ? { caller: groupName(channel), avatar: groupIcon(channel), group: true }
            : { caller: displayName(user), avatar: avatarOf(user), group: false };
        ringingCalls.set(channelId, info);
        Native.send({ type: "call", state: "ringing", ...info, channelId });
    } else if (!ringsMe && ringingCalls.has(channelId)) {
        endCall(channelId);
    }
}

// Joining updates the voice store a moment after the ringing list, so this waits a little
function endCall(channelId: string) {
    const info = ringingCalls.get(channelId);
    if (!info)
        return;
    ringingCalls.delete(channelId);
    setTimeout(() => {
        const reason = SelectedChannelStore.getVoiceChannelId() === channelId ? "accepted"
            : declinedCalls.delete(channelId) ? "declined" : "missed";
        Native.send({ type: "call", state: "ended", reason, ...info, channelId });
    }, 400);
}

function snowflakeTime(id: string | null | undefined): number {
    return id ? Number(BigInt(id) >> 22n) + 1420070400000 : 0;
}

function newestFirst(a: any, b: any) {
    return snowflakeTime(b.lastMessageId) - snowflakeTime(a.lastMessageId);
}

function contactOf(userId: string, channel: any | null) {
    const user = UserStore.getUser(userId);
    return {
        user_id: userId,
        channel_id: channel?.id ?? null,
        name: displayName(user),
        username: user?.username ?? "",
        avatar: avatarOf(user),
        group: false,
        unread: channel ? ReadStateStore.hasUnread?.(channel.id) ?? false : false,
        mentions: channel ? ReadStateStore.getMentionCount?.(channel.id) ?? 0 : 0
    };
}

function groupContact(channel: any) {
    return {
        user_id: "",
        channel_id: channel.id,
        name: groupName(channel),
        username: `group · ${(channel.recipients?.length ?? 0) + 1} people`,
        avatar: groupIcon(channel),
        group: true,
        unread: ReadStateStore.hasUnread?.(channel.id) ?? false,
        mentions: ReadStateStore.getMentionCount?.(channel.id) ?? 0
    };
}

// Direct messages and groups, newest first, then friends nobody wrote to yet
function contacts() {
    const channels = Object.values<any>(ChannelStore.getMutablePrivateChannels?.() ?? {})
        .filter(c => (c.type === 1 || c.type === 3) && c.recipients?.length)
        .sort(newestFirst);
    const out = channels.map(c => c.type === 3 ? groupContact(c) : contactOf(c.recipients[0], c));
    const seen = new Set(out.map(c => c.user_id));
    for (const id of RelationshipStore.getFriendIDs?.() ?? [])
        if (!seen.has(id))
            out.push(contactOf(id, null));
    return out.slice(0, 300);
}

async function dmChannel(userId: string): Promise<string> {
    const existing = ChannelStore.getDMFromUserId?.(userId);
    if (existing)
        return existing;
    const { body } = await RestAPI.post({ url: "/users/@me/channels", body: { recipients: [userId] } });
    return body.id;
}

async function run(command: any): Promise<unknown> {
    switch (command?.cmd) {
        case "state":
            sendSelf();
            Native.send(voiceState());
            return null;
        case "contacts":
            return contacts();
        case "open_dm": {
            const channelId = command.channelId || await dmChannel(command.userId);
            focusWindow();
            NavigationRouter.transitionTo(`/channels/@me/${channelId}`);
            return null;
        }
        case "call_user": {
            const channelId = command.channelId || await dmChannel(command.userId);
            focusWindow();
            ChannelActions.selectVoiceChannel(channelId);
            CallActions.ring(channelId);
            return null;
        }
        case "send_dm": {
            const channelId = command.channelId || await dmChannel(command.userId);
            await sendMessage(channelId, { content: String(command.content ?? "") });
            return null;
        }
        case "accept_call":
            focusWindow();
            ChannelActions.selectVoiceChannel(command.channelId);
            return null;
        case "decline_call":
            declinedCalls.add(command.channelId);
            CallActions.stopRinging(command.channelId);
            return null;
        case "open_channel":
            focusWindow();
            NavigationRouter.transitionTo(`/channels/${command.guildId ?? "@me"}/${command.channelId}`);
            return null;
        case "toggle_mute":
            AudioActions.toggleSelfMute();
            return null;
        case "toggle_deafen":
            AudioActions.toggleSelfDeaf();
            return null;
        case "leave_voice":
            ChannelActions.selectVoiceChannel(null);
            return null;
        default:
            throw new Error(`unknown command ${command?.cmd}`);
    }
}

// Every command with an id gets an answer, the bridge waits for it
async function handle(command: any) {
    try {
        const data = await run(command);
        if (command?.id)
            Native.send({ type: "reply", id: command.id, ok: true, data });
    } catch (e) {
        console.warn("[tauBridge]", command?.cmd, e);
        if (command?.id)
            Native.send({ type: "reply", id: command.id, ok: false, error: String((e as any)?.message ?? e) });
    }
}

// Message types someone wrote: default, reply, slash command, context menu command
const USER_MESSAGE_TYPES = new Set([0, 19, 20, 23]);

export default definePlugin({
    name: "TauBridge",
    description: "Shows Discord in the tauOS shell: messages, calls and your voice channel",
    authors: [{ name: "vxnsin", id: 0n }],

    flux: {
        MESSAGE_CREATE({ message, optimistic }: any) {
            if (optimistic)
                return;
            const me = UserStore.getCurrentUser();
            if (!me || message.author?.id === me.id || !USER_MESSAGE_TYPES.has(message?.type ?? 0))
                return;
            const channel = ChannelStore.getChannel(message.channel_id);
            const isDm = channel?.isPrivate?.() ?? false;
            const mentioned = message.mention_everyone || (message.mentions ?? []).some((u: any) => u.id === me.id);
            if (!isDm && !mentioned)
                return;
            const content = message.content || (message.attachments?.length ? "(attachment)" : "");
            if (!content)
                return;
            const kind = channel?.type === 3 ? "group" : channel?.guild_id ? "server" : "dm";
            Native.send({
                type: "message",
                kind,
                author: message.author.global_name ?? message.author.username,
                channel: kind === "group" ? groupName(channel) : channel?.name ?? "",
                guild: channel?.guild_id ? GuildStore.getGuild(channel.guild_id)?.name ?? "" : "",
                content,
                channelId: message.channel_id,
                guildId: channel?.guild_id ?? null
            });
        },

        VOICE_STATE_UPDATES({ voiceStates }: any) {
            const me = UserStore.getCurrentUser()?.id;
            const mine = SelectedChannelStore.getVoiceChannelId();
            if (voiceStates.some((s: any) => s.userId === me || (mine && (s.channelId === mine || s.oldChannelId === mine))))
                sendVoice();
        },

        CALL_CREATE({ channelId, ringing, ongoingRings }: any) {
            handleCall(channelId, ringingUsers(ringing, ongoingRings));
        },

        CALL_UPDATE({ channelId, ringing, ongoingRings }: any) {
            handleCall(channelId, ringingUsers(ringing, ongoingRings));
        },

        CALL_DELETE({ channelId }: any) {
            endCall(channelId);
        },

        // the store changes right after the event, so it is read a moment later
        AUDIO_TOGGLE_SELF_MUTE() {
            setTimeout(sendSelf, 50);
            sendVoice();
        },

        AUDIO_TOGGLE_SELF_DEAF() {
            setTimeout(sendSelf, 50);
            sendVoice();
        },

        VOICE_CHANNEL_SELECT() {
            speaking.clear();
            sendVoice();
        },

        SPEAKING({ userId, speakingFlags }: any) {
            const now = !!speakingFlags;
            if (now === speaking.has(userId))
                return;
            if (now)
                speaking.add(userId);
            else
                speaking.delete(userId);
            sendVoice();
        }
    },

    start() {
        Native.connect();
        // the native side cannot call into the renderer, so commands are picked up here
        commandPoll = setInterval(async () => {
            for (const command of await Native.takeCommands())
                handle(command);
        }, 250);
    },

    stop() {
        clearInterval(commandPoll);
        clearTimeout(voiceTimer);
        ringingCalls.clear();
        declinedCalls.clear();
        speaking.clear();
        Native.disconnect();
    }
});
