using System;
using System.Threading.Tasks;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The voice note being recorded.</summary>
public sealed partial class VoiceViewModel(ICore core, OpenChat openChat, ToastViewModel toast) : ObservableObject
{
    static readonly TimeSpan SampleInterval = TimeSpan.FromMilliseconds(100);

    bool _isSampling;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsActive), nameof(IsInactive), nameof(IsPaused), nameof(IsRecording), nameof(IsPreviewing), nameof(Meter), nameof(Time))]
    public partial RecordingState Recording { get; private set; } = core.VoiceState();

    /// <summary>It says how far the preview of the paused note is.</summary>
    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsPreviewing), nameof(Meter), nameof(Time))]
    public partial PlaybackState Playback { get; private set; } = core.Playback();

    public bool IsActive => Recording.Active;
    public bool IsInactive => !IsActive;
    public bool IsPaused => Recording.Paused;
    public bool IsRecording => !IsPaused;
    /// <summary>The paused note is being listened to.</summary>
    public bool IsPreviewing => Recording.Previewing && !Playback.Paused;
    /// <summary>Progress of the preview, or the microphone level while recording.</summary>
    public double Meter => IsPaused ? PreviewProgress : Recording.Level;
    public string Time => Format.Duration(IsPaused && Recording.Previewing ? Playback.Position : Recording.Seconds);

    double PreviewProgress => Recording.Previewing ? Playback.Progress() : 0;

    public void Refresh()
    {
        Playback = core.Playback();
        Recording = core.VoiceState();
    }

    /// <summary>Start a note, or go on with the paused one.</summary>
    public void Record()
    {
        ShowError(core.VoiceRecord());
        Refresh();
        _ = Sample();
    }

    public void PauseOrResume()
    {
        if (IsPaused)
        {
            Record();
            return;
        }
        ShowError(core.VoicePause());
        Refresh();
    }

    public void TogglePreview() => core.VoicePreviewToggle();

    public void Discard()
    {
        core.VoiceDiscard();
        Refresh();
    }

    public void DiscardIfActive()
    {
        if (IsActive) Discard();
    }

    /// <summary>Returns whether the note is on its way.</summary>
    public bool Send(string? replyTo)
    {
        if (openChat.Id is not string chat) return false;
        var error = core.VoiceSend(chat, replyTo);
        ShowError(error);
        Refresh();
        return error == null;
    }

    void ShowError(string? error)
    {
        if (error != null) toast.Show(error);
    }

    /// <summary>The core doesn't notify the mic level and the time, so ask for them while a note is open.</summary>
    async Task Sample()
    {
        if (_isSampling) return;
        _isSampling = true;
        while (IsActive)
        {
            await Task.Delay(SampleInterval);
            Refresh();
        }
        _isSampling = false;
    }
}
