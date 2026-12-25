using System.Collections.Generic;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The audio that is playing.</summary>
public sealed class PlayerViewModel(ICore core, OpenChat openChat)
{
    /// <summary>Move the audio that plays among these messages.</summary>
    public void Refresh(IEnumerable<MessageRow> messages)
    {
        var playback = core.Playback();
        foreach (var message in messages) message.UpdatePlayback(playback);
    }

    public void PlayOrPause(MessageRow message)
    {
        if (openChat.Id is string chat) core.PlayOrPause(chat, message.Id);
    }

    /// <summary>Play an audio message from a fraction (from 0 to 1) of its length.</summary>
    public void PlayFrom(MessageRow message, double fraction)
    {
        if (openChat.Id is string chat) core.PlayFrom(chat, message.Id, fraction);
    }
}
