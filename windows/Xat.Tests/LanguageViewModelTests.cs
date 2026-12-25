using Microsoft.VisualStudio.TestTools.UnitTesting;
using Xat.ViewModels;

namespace Xat.Tests;

[TestClass]
public class LanguageViewModelTests
{
    readonly FakeLanguageStore _store = new();

    [TestMethod]
    public void WithoutAChoiceItFollowsTheSystem()
    {
        var model = new LanguageViewModel(_store);
        Assert.AreEqual(0, model.SelectedIndex);
        Assert.IsFalse(model.NeedsRestart);
        Assert.AreEqual(4, model.Names.Count);
    }

    [TestMethod]
    public void TheChoiceIsKeptAndAsksToRestart()
    {
        var model = new LanguageViewModel(_store);
        model.SelectedIndex = 1;
        Assert.AreEqual("ca", _store.Code);
        Assert.IsTrue(model.NeedsRestart);
        var next = new LanguageViewModel(_store);
        Assert.AreEqual(1, next.SelectedIndex);
        Assert.IsFalse(next.NeedsRestart);
    }

    [TestMethod]
    public void GoingBackToTheSystemForgetsTheChoice()
    {
        _store.Code = "es";
        var model = new LanguageViewModel(_store);
        model.SelectedIndex = 0;
        Assert.IsNull(_store.Code);
        Assert.IsTrue(model.NeedsRestart);
    }

    [TestMethod]
    public void AListWithoutASelectionKeepsTheChoice()
    {
        _store.Code = "en";
        var model = new LanguageViewModel(_store);
        model.SelectedIndex = -1;
        Assert.AreEqual("en", _store.Code);
    }
}
