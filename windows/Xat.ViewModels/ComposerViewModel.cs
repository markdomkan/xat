using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using System.Threading;
using System.Threading.Tasks;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// The message being written: a new one, a reply or an edit.
public sealed partial class ComposerViewModel : ObservableObject
{
    static readonly TimeSpan TypingPause = TimeSpan.FromMilliseconds(600);

    readonly IWaCore core;
    CancellationTokenSource typing = new();
    string? chat;
    /// Link whose card the user closed with ✕; it goes out as plain text.
    string? dismissedLink;

    public ComposerViewModel(IWaCore core)
    {
        this.core = core;
        Attachments.CollectionChanged += (_, _) =>
        {
            // Files and the link card share a row; the text is a caption while files are attached.
            RefreshLink();
            OnPropertyChanged(nameof(HasAttachments));
            OnPropertyChanged(nameof(CanSend));
            OnPropertyChanged(nameof(CanRecord));
            OnPropertyChanged(nameof(Placeholder));
        };
    }

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CanSend), nameof(CanRecord))]
    public partial string Draft { get; set; } = "";

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsEditing), nameof(CanAttach), nameof(EditedText), nameof(CanSend), nameof(CanRecord))]
    public partial MessageItem? Editing { get; private set; }

    /// Whether files and voice messages can be sent to this chat.
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CanAttach), nameof(CanRecord))]
    public partial bool TakesFiles { get; set; }

    /// The message the next text, file or voice note answers.
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsReplying), nameof(ReplySummary), nameof(Placeholder))]
    public partial MessageItem? ReplyingTo { get; private set; }

    /// Preview card of the first link in the draft, sent with the message unless dismissed.
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasLink), nameof(LinkLoading), nameof(LinkTitle), nameof(LinkDescription),
        nameof(HasLinkDescription), nameof(LinkDomain), nameof(LinkThumbnail), nameof(HasLinkThumbnail))]
    public partial DraftLink? DraftLink { get; private set; }

    public ObservableCollection<string> Attachments { get; } = [];

    // Mentions
    /// The people picked for this draft. The core tags the ones still named in the text.
    readonly List<MentionItem> mentions = [];
    /// Where the `@` whose list the user closed with Esc is.
    uint? dismissedMention;
    readonly HashSet<string> avatarsRequested = [];
    int? cursor;

    /// The cursor in the draft; `null` when it is at the end.
    public int? Cursor
    {
        get => cursor;
        set
        {
            if (value == cursor) return;
            cursor = value;
            RefreshMentions();
        }
    }
    /// The draft may have changed since the box said where the cursor was.
    int CursorInDraft => Math.Min(cursor ?? Draft.Length, Draft.Length);

    uint mentionStart;
    /// Who can be tagged by the `@` being typed.
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasSuggestions))]
    public partial MentionCandidate[] Suggestions { get; private set; } = [];
    public bool HasSuggestions => Suggestions.Length > 0;
    /// The one that Enter picks.
    [ObservableProperty]
    public partial int SelectedSuggestion { get; set; }

    /// The box has to put its cursor here, after picking someone.
    public event Action<int>? CursorMoved;

    public bool IsEditing => Editing != null;
    public bool CanAttach => TakesFiles && !IsEditing;
    public string EditedText => Editing?.Text ?? "";
    public bool IsReplying => ReplyingTo != null;
    public string ReplySummary => ReplyingTo?.Summary ?? "";
    public bool HasAttachments => Attachments.Count > 0;
    public bool CanSend => Draft.Trim().Length > 0 || HasAttachments || IsEditing;
    public bool CanRecord => TakesFiles && !CanSend;
    public string Placeholder => HasAttachments ? Texts.T(TextKey.AddCaption) : IsReplying ? Texts.T(TextKey.Reply) : Texts.T(TextKey.MessagePlaceholder);

    public bool HasLink => DraftLink != null;
    public bool LinkLoading => DraftLink is { Preview: null };
    public string LinkTitle => DraftLink?.Preview is not LinkItem p ? Texts.T(TextKey.LoadingPreview) : p.Title.Length > 0 ? p.Title : p.Domain;
    public string LinkDescription => DraftLink?.Preview?.Description ?? "";
    public bool HasLinkDescription => LinkDescription.Length > 0;
    public string LinkDomain => DraftLink?.Preview?.Domain ?? "";
    public string? LinkThumbnail => DraftLink?.Preview?.ThumbPath;
    public bool HasLinkThumbnail => LinkThumbnail != null;

    /// Start from scratch in another chat.
    public void Open(string? jid)
    {
        chat = jid;
        Clear();
    }

    public void Send()
    {
        if (chat == null || !CanSend) return;
        // The text box separates lines with \r.
        var text = Draft.Replace("\r\n", "\n").Replace('\r', '\n').Trim();
        if (Editing is MessageItem message)
        {
            if (text.Length > 0 && text != message.Text) core.EditMessage(chat, message.Id, text, [.. mentions]);
        }
        else if (HasAttachments)
        {
            core.SendFiles(chat, [.. Attachments], text, [.. mentions], ReplyingTo?.Id);
        }
        else
        {
            var link = core.ComposerLink(chat, text, false)?.Link;
            core.SendText(chat, text, [.. mentions], ReplyingTo?.Id, dismissedLink == null || link != dismissedLink);
        }
        Clear();
    }

    void Clear()
    {
        Editing = null;
        ReplyingTo = null;
        Attachments.Clear();
        cursor = null;
        mentions.Clear();
        dismissedMention = null;
        Draft = "";
        // An empty draft stays empty: nothing above would take the list away.
        RefreshMentions();
        dismissedLink = null;
        RefreshLink();
    }

    public void StartEdit(MessageItem message)
    {
        ReplyingTo = null;
        Editing = message;
        Attachments.Clear();
        cursor = null;
        mentions.Clear();
        mentions.AddRange(message.Mentions);
        Draft = message.Text;
        RefreshLink();
    }

    public void CancelEdit()
    {
        if (!IsEditing) return;
        Editing = null;
        mentions.Clear();
        Draft = "";
    }

    /// Answer a message: keeps whatever is already typed.
    public void StartReply(MessageItem message)
    {
        CancelEdit();
        ReplyingTo = message;
    }

    public void CancelReply() => ReplyingTo = null;

    public void Attach(IEnumerable<string> paths)
    {
        if (chat == null || !CanAttach) return;
        foreach (var path in paths)
            if (path.Length > 0 && !Attachments.Contains(path)) Attachments.Add(path);
    }

    public void RefreshMentions()
    {
        var found = chat != null && Draft.Length > 0 ? core.MentionSuggestions(chat, Draft, (uint)CursorInDraft) : null;
        if (found != null && JustPicked((int)found.Start)) found = null;
        if (found?.Start != dismissedMention) dismissedMention = null;
        else found = null;
        var people = found?.People ?? [];
        mentionStart = found?.Start ?? 0;
        if (people.SequenceEqual(Suggestions)) return;
        // Keep the choice while only pictures change; typing starts again at the first one.
        var same = people.Select(p => p.Jid).SequenceEqual(Suggestions.Select(p => p.Jid));
        var selected = same ? SelectedSuggestion : 0;
        Suggestions = people;
        SelectedSuggestion = selected;
        foreach (var person in people)
            if (person.AvatarPath == null && avatarsRequested.Add(person.AvatarJid)) core.RequestAvatar(person.AvatarJid);
    }

    /// Right after picking "Ana" nothing is being typed, though "Ana Maria" would fit too.
    bool JustPicked(int start)
    {
        var typed = Draft[start..CursorInDraft];
        return mentions.Any(m => typed == $"@{m.Name} ");
    }

    public void MoveSuggestion(int step)
    {
        var count = Suggestions.Length;
        if (count > 0) SelectedSuggestion = (SelectedSuggestion + step + count) % count;
    }

    public void DismissSuggestions()
    {
        dismissedMention = mentionStart;
        Suggestions = [];
    }

    /// Put the name of this person, or of the selected one, in place of what was typed after the `@`.
    public void Mention(MentionCandidate? person = null)
    {
        if (!HasSuggestions) return;
        person ??= Suggestions[Math.Clamp(SelectedSuggestion, 0, Suggestions.Length - 1)];
        var (start, end) = ((int)mentionStart, CursorInDraft);
        var tag = $"@{person.Name} ";
        mentions.Add(new MentionItem(person.Jid, person.Name));
        cursor = start + tag.Length;
        Draft = string.Concat(Draft.AsSpan(0, start), tag, Draft.AsSpan(end));
        CursorMoved?.Invoke(start + tag.Length);
    }

    partial void OnDraftChanged(string value)
    {
        RefreshMentions();
        RefreshLink();
        typing.Cancel();
        typing = new();
        _ = FetchLinkAfterPause(typing.Token);
    }

    /// Build the preview after a short pause in typing, like WhatsApp, not on every key.
    async Task FetchLinkAfterPause(CancellationToken cancelled)
    {
        try { await Task.Delay(TypingPause, cancelled); }
        catch (OperationCanceledException) { return; }
        RefreshLink(fetch: true);
    }

    public void RefreshLink(bool fetch = false)
    {
        var fresh = chat != null && !IsEditing && !HasAttachments ? core.ComposerLink(chat, Draft, fetch) : null;
        DraftLink = fresh?.Link == dismissedLink ? null : fresh;
    }

    /// ✕ on the card: send this link without a preview.
    public void DismissLink()
    {
        dismissedLink = DraftLink?.Link;
        DraftLink = null;
    }
}
