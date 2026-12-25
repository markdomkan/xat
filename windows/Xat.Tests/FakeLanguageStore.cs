using Xat.ViewModels;

namespace Xat.Tests;

sealed class FakeLanguageStore : ILanguageStore
{
    public string? Code { get; set; }

    public string? Read() => Code;

    public void Write(string? code) => Code = code;
}
