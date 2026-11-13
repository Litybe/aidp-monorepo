var builder = WebApplication.CreateBuilder(args);
builder.Services.AddControllers();
builder.Services.AddSingleton<OrderService.Services.IOrderRepository, OrderService.Services.InMemoryOrderRepository>();
builder.Services.AddSingleton<OrderService.Services.AmountParser>();
var app = builder.Build();
app.MapControllers();
app.Run();
