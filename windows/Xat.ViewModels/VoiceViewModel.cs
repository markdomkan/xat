using System;
using System.Threading.Tasks;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// The voice note being recorded. The methods that can fail return the error for the user.
public sealed partial class VoiceViewModel(IWaCore core) : ObservableObject
{
    const string PreviewId = "__voice_preview__";
    static readonly TimeSpan SampleEvery = TimeSpan.FromMilliseconds(100);

    PlaybackState playback = new(null, false, 0, 0);
    bool sampling;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsActive), nameof(IsInactive), nameof(IsPaused), nameof(IsRecording), nameof(IsPreviewing), nameof(Meter), nameof(Time))]
    public partial RecordingState Recording { get; private set; } = new(false, false, 0, 0);

    public bool IsActive => Recording.Active;
    public bool IsInactive => !IsActive;
    public bool IsPaused => Recording.Paused;
    public bool IsRecording => !IsPaused;
    /// The paused note is being listened to.
    public bool IsPreviewing => HasPreview && !playback.Paused;
    /// Progress of the preview, or the microphone level while recording.
    public double Meter => !IsPaused ? Recording.Level
        : HasPreview && playback.Duration > 0 ? Math.Min(playback.Position / playback.Duration, 1) : 0;
    public string Time => Format.Duration(IsPaused && HasPreview ? playback.Position : Recording.Seconds);

    bool HasPreview => playback.PlayingId == PreviewId;

    public void Refresh(PlaybackState now)
    {
        playback = now;
        Recording = core.VoiceState();
        // They also depend on the playback, which may be all that changed.
        OnPropertyChanged(nameof(IsPreviewing));
        OnPropertyChanged(nameof(Meter));
        OnPropertyChanged(nameof(Time));
    }

    /// Start a note, or go on with the paused one.
    public string? Record()
    {
        var error = core.VoiceRecord();
        Refresh(playback);
        _ = Sample();
        return error;
    }

    public string? PauseOrResume()
    {
        if (IsPaused) return Record();
        var error = core.VoicePause();
        Refresh(playback);
        return error;
    }

    public void TogglePreview() => core.VoicePreviewToggle();

    public void Discard()
    {
        core.VoiceDiscard();
        Refresh(playback);
    }

    public string? Send(string chat, string? replyTo)
    {
        var error = core.VoiceSend(chat, replyTo);
        Refresh(playback);
        return error;
    }

    /// The core doesn't notify the mic level and the time, so ask for them while a note is open.
    async Task Sample()
    {
        if (sampling) return;
        sampling = true;
        while (IsActive)
        {
            await Task.Delay(SampleEvery);
            Refresh(playback);
        }
        sampling = false;
    }
}
