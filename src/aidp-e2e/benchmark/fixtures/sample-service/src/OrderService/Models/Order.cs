namespace OrderService.Models;

public record Order(string Id, string CustomerId, decimal Amount, string Currency, string Status);
