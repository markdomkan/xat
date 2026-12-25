using Microsoft.VisualStudio.TestTools.UnitTesting;
using Xat.ViewModels;
using static Xat.Tests.Sample;

namespace Xat.Tests;

[TestClass]
public class VoiceViewModelTests
{
    readonly FakeCore _core = new();
    readonly VoiceViewModel _voice;

    public VoiceViewModelTests() => _voice = new(_core, new OpenChat { Id = Ana }, new ToastViewModel());

    [TestMethod]
    public void WhileRecordingItShowsTheMicrophone()
    {
        _core.Recording = new(true, false, false, 65, 0.5f);
        _voice.Refresh();
        Assert.AreEqual((true, 0.5, "1:05"), (_voice.IsRecording, _voice.Meter, _voice.Time));
    }

    [TestMethod]
    public void APausedNoteShowsHowFarItsPreviewIs()
    {
        _core.Recording = new(true, true, false, 10, 0);
        _voice.Refresh();
        Assert.AreEqual((false, 0.0, "0:10"), (_voice.IsPreviewing, _voice.Meter, _voice.Time));

        _core.Recording = _core.Recording with { Previewing = true };
        _core.Now = new("preview", false, 2.5, 10);
        _voice.Refresh();
        Assert.AreEqual((true, 0.25, "0:02"), (_voice.IsPreviewing, _voice.Meter, _voice.Time));

        _core.Now = _core.Now with { Paused = true };
        _voice.Refresh();
        Assert.IsFalse(_voice.IsPreviewing);
    }

    [TestMethod]
    public void WithoutAChatNothingIsSent()
    {
        VoiceViewModel voice = new(_core, new OpenChat(), new ToastViewModel());
        Assert.IsFalse(voice.Send(null));
        Assert.IsEmpty(_core.Calls);
    }
}
