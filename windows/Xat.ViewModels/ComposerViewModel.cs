using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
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

    public bool IsEditing => Editing != null;
    public bool CanAttach => !IsEditing;
    public string EditedText => Editing?.Text ?? "";
    public bool IsReplying => ReplyingTo != null;
    public string ReplySummary => ReplyingTo?.Summary ?? "";
    public bool HasAttachments => Attachments.Count > 0;
    public bool CanSend => Draft.Trim().Length > 0 || HasAttachments || IsEditing;
    public bool CanRecord => !CanSend;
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
    public void Open(string jid)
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
            if (text.Length > 0 && text != message.Text) core.EditMessage(chat, message.Id, text);
        }
        else if (HasAttachments)
        {
            core.SendFiles(chat, [.. Attachments], text, ReplyingTo?.Id);
        }
        else
        {
            var link = core.ComposerLink(text, false)?.Link;
            core.SendText(chat, text, ReplyingTo?.Id, dismissedLink == null || link != dismissedLink);
        }
        Clear();
    }

    void Clear()
    {
        Editing = null;
        ReplyingTo = null;
        Attachments.Clear();
        Draft = "";
        dismissedLink = null;
        RefreshLink();
    }

    public void StartEdit(MessageItem message)
    {
        ReplyingTo = null;
        Editing = message;
        Attachments.Clear();
        Draft = message.Text;
        RefreshLink();
    }

    public void CancelEdit()
    {
        if (!IsEditing) return;
        Editing = null;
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
        if (chat == null || IsEditing) return;
        foreach (var path in paths)
            if (path.Length > 0 && !Attachments.Contains(path)) Attachments.Add(path);
    }

    partial void OnDraftChanged(string value)
    {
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
        var fresh = chat != null && !IsEditing && !HasAttachments ? core.ComposerLink(Draft, fetch) : null;
        DraftLink = fresh?.Link == dismissedLink ? null : fresh;
    }

    /// ✕ on the card: send this link without a preview.
    public void DismissLink()
    {
        dismissedLink = DraftLink?.Link;
        DraftLink = null;
    }
}
