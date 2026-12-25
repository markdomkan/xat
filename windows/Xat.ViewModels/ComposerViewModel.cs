using System;
using System.Collections.Generic;
using System.Collections.ObjectModel;
using System.Linq;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The message being written: a new one, a reply or an edit.</summary>
public sealed partial class ComposerViewModel : ObservableObject
{
    readonly ICore _core;
    readonly OpenChat _openChat;
    int? _cursor;

    public ComposerViewModel(ICore core, OpenChat openChat)
    {
        _core = core;
        _openChat = openChat;
        Mentions = new MentionsViewModel(core, openChat);
        Link = new DraftLinkViewModel(core, openChat);
        Attachments.CollectionChanged += (_, _) => OnAttachmentsChanged();
    }

    public MentionsViewModel Mentions { get; }
    public DraftLinkViewModel Link { get; }
    public ObservableCollection<Attachment> Attachments { get; } = [];

    /// <summary>The box has to put its cursor here, after picking someone.</summary>
    public event Action<int>? CursorMoved;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CanSend), nameof(CanRecord))]
    public partial string Draft { get; set; } = "";

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsEditing), nameof(CanAttach), nameof(EditedText), nameof(CanSend), nameof(CanRecord))]
    public partial MessageItem? Editing { get; private set; }

    /// <summary>Whether files and voice messages can be sent to this chat.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CanAttach), nameof(CanRecord))]
    public partial bool TakesFiles { get; set; }

    /// <summary>The message the next text, file or voice note answers.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsReplying), nameof(ReplySummary), nameof(Placeholder))]
    public partial MessageItem? ReplyingTo { get; private set; }

    public bool IsEditing => Editing != null;
    public bool IsReplying => ReplyingTo != null;
    public bool HasAttachments => Attachments.Count > 0;
    public bool CanAttach => TakesFiles && !IsEditing;
    public bool CanSend => Text.Length > 0 || HasAttachments || IsEditing;
    public bool CanRecord => TakesFiles && !CanSend;
    public string EditedText => Editing?.Text ?? "";
    public string ReplySummary => ReplyingTo?.Summary ?? "";
    public string Placeholder => Texts.T(HasAttachments ? TextKey.AddCaption : IsReplying ? TextKey.Reply : TextKey.MessagePlaceholder);

    /// <summary>The draft as it is sent. The text box separates lines with \r.</summary>
    string Text => Draft.ReplaceLineEndings("\n").Trim();

    /// <summary>Files and the card share a row, and an edited message keeps its own: only a new text has one.</summary>
    string? TextWithLink => IsEditing || HasAttachments ? null : Draft;

    public void Refresh()
    {
        Link.Refresh();
        RefreshMentions();
    }

    /// <summary>Nothing written, for another chat or the next message.</summary>
    public void StartOver()
    {
        Editing = null;
        ReplyingTo = null;
        Attachments.Clear();
        Mentions.StartOver();
        _cursor = null;
        Draft = "";
        Link.StartOver();
    }

    partial void OnDraftChanged(string value)
    {
        RefreshMentions();
        Link.Typed(TextWithLink);
    }

    void OnAttachmentsChanged()
    {
        Link.Show(TextWithLink);
        OnPropertyChanged(nameof(HasAttachments));
        OnPropertyChanged(nameof(CanSend));
        OnPropertyChanged(nameof(CanRecord));
        OnPropertyChanged(nameof(Placeholder));
    }

    // Sending

    public void Send()
    {
        if (_openChat.Id is not string chat || !CanSend) return;
        if (Editing is MessageItem message) SendEdit(chat, message);
        else if (HasAttachments) _core.SendFiles(chat, [.. Attachments.Select(a => a.Path)], Text, Mentions.Picked, ReplyingTo?.Id);
        else _core.SendText(chat, Text, Mentions.Picked, ReplyingTo?.Id, Link.IsWantedIn(Text));
        StartOver();
    }

    void SendEdit(string chat, MessageItem message)
    {
        if (Text.Length > 0 && Text != message.Text) _core.EditMessage(chat, message.Id, Text, Mentions.Picked);
    }

    public void Attach(IEnumerable<string> paths)
    {
        if (_openChat.Id == null || !CanAttach) return;
        foreach (var file in paths.Where(p => p.Length > 0).Select(p => new Attachment(p)).Except(Attachments).ToArray()) Attachments.Add(file);
    }

    public void Detach(Attachment file) => Attachments.Remove(file);

    // Editing and replying

    public void StartEdit(MessageItem message)
    {
        ReplyingTo = null;
        Editing = message;
        Attachments.Clear();
        Mentions.StartOver(message.Mentions);
        _cursor = null;
        Draft = message.Text;
        Link.Show(TextWithLink);
    }

    public void CancelEdit()
    {
        if (!IsEditing) return;
        Editing = null;
        Mentions.StartOver();
        Draft = "";
    }

    /// <summary>Answer a message: keeps whatever is already typed.</summary>
    public void StartReply(MessageItem message)
    {
        CancelEdit();
        ReplyingTo = message;
    }

    public void CancelReply() => ReplyingTo = null;

    // Mentions

    /// <summary>The user moved the cursor in the box.</summary>
    public void MoveCursor(int position)
    {
        if (position == _cursor) return;
        _cursor = position;
        RefreshMentions();
    }

    /// <summary>The draft may have changed since the box said where the cursor was. Until it says it, it is at the end.</summary>
    int CursorInDraft => Math.Min(_cursor ?? Draft.Length, Draft.Length);

    void RefreshMentions() => Mentions.Refresh(Draft, CursorInDraft);

    /// <summary>Put the name of this person, or of the selected one, in place of what was typed after the `@`.</summary>
    public void Mention(MentionCandidate? person = null)
    {
        var end = CursorInDraft;
        if (Mentions.Pick(person) is not var (start, tag)) return;
        var position = start + tag.Length;
        _cursor = position;
        Draft = string.Concat(Draft.AsSpan(0, start), tag, Draft.AsSpan(end));
        CursorMoved?.Invoke(position);
    }
}
