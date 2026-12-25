using System;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The files of the messages of the open chat.</summary>
public sealed class FilesViewModel(ICore core, OpenChat openChat, Action<string> openFile)
{
    /// <summary>Open the files that the core has just downloaded for the user.</summary>
    public void Refresh()
    {
        if (openChat.Id is not string chat) return;
        foreach (var file in core.TakeFilesToOpen(chat)) openFile(file.Path);
    }

    /// <summary>The row is on screen: the core downloads pictures and stickers by itself.</summary>
    public void Seen(MessageRow message)
    {
        if (openChat.Id is string chat && message.IsVisual) core.MessageSeen(chat, message.Id);
    }

    /// <summary>Open the file of a message; the core downloads it first if needed.</summary>
    public void Open(MessageRow message)
    {
        if (openChat.Id is string chat) core.OpenFile(chat, message.Id);
    }

    /// <summary>Write down what an audio says.</summary>
    public void Transcribe(MessageRow message)
    {
        if (openChat.Id is string chat) core.Transcribe(chat, message.Id);
    }
}
