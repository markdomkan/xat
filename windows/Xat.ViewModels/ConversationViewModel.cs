using System;
using System.Collections.ObjectModel;
using System.Linq;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The messages of the open chat, and what can be done with them.</summary>
public sealed partial class ConversationViewModel(ICore core, IRowFactory rows, OpenChat openChat, ComposerViewModel composer, ToastViewModel toast) : ObservableObject
{
    public ObservableCollection<MessageRow> Messages { get; } = [];

    /// <summary>Show a message of the conversation.</summary>
    public event Action<MessageRow>? ScrollRequested;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(Name), nameof(Subtitle), nameof(HasSubtitle), nameof(Avatar), nameof(CanAttach))]
    public partial ChatHeader? Header { get; private set; }

    public string Name => Header?.Name ?? "";
    public string Subtitle => Header?.Subtitle ?? "";
    public bool HasSubtitle => Subtitle.Length > 0;
    public string? Avatar => Header?.AvatarPath;
    /// <summary>Whether files and voice messages can be sent to this chat.</summary>
    public bool CanAttach => Header?.CanAttach ?? false;

    /// <summary>The emojis to offer first.</summary>
    public string[] QuickReactions { get; } = core.QuickReactions();

    public void Refresh()
    {
        if (openChat.Id is not string chat)
        {
            Header = null;
            Messages.Clear();
            return;
        }
        Header = core.ChatHeader(chat);
        KeyedList.Update(Messages, RowsOf(core.Messages(chat), Header.IsGroup), m => m.Id);
    }

    /// <summary>A row for each message: the one it already has, unless what it shows changed.</summary>
    MessageRow[] RowsOf(MessageItem[] fresh, bool isGroup)
    {
        var existing = Messages.ToDictionary(m => m.Id);
        var updated = new MessageRow[fresh.Length];
        for (var i = 0; i < fresh.Length; i++)
        {
            var isFirstOfDay = i == 0 || !Format.IsSameDay(fresh[i - 1].Ts, fresh[i].Ts);
            var stays = existing.TryGetValue(fresh[i].Id, out var old) && old.IsFirstOfDay == isFirstOfDay && old.Item.LooksLike(fresh[i]);
            updated[i] = stays ? old! : rows.Message(fresh[i], isFirstOfDay, isGroup);
        }
        return updated;
    }

    public void ScrollToEnd()
    {
        if (Messages.Count > 0) ScrollRequested?.Invoke(Messages[^1]);
    }

    /// <summary>Show the message that a reply quotes.</summary>
    public void ShowQuoted(string id)
    {
        if (Messages.FirstOrDefault(m => m.Id == id) is MessageRow original) ScrollRequested?.Invoke(original);
        else toast.Show(Texts.T(TextKey.OriginalNotLoaded));
    }

    /// <summary>Reply to the newest message that can be answered.</summary>
    public void ReplyToLast()
    {
        if (Messages.LastOrDefault(m => m.CanReply) is MessageRow last) composer.StartReply(last.Item);
    }

    /// <summary>The emojis whose name contains the text, or all of them.</summary>
    public EmojiGroup[] Emojis(string text) => core.Emojis(text);

    /// <summary>React with an emoji, or remove the reaction if it already is that one.</summary>
    public void React(MessageRow message, string emoji)
    {
        if (openChat.Id is string chat) core.ToggleReaction(chat, message.Id, emoji);
    }

    public void DeleteForEveryone(MessageRow message)
    {
        if (openChat.Id is string chat) core.DeleteForEveryone(chat, message.Id);
    }

    public void DeleteForMe(MessageRow message)
    {
        if (openChat.Id is string chat) core.DeleteForMe(chat, message.Id);
    }
}
